//! O conteúdo de um arquivo que se copia: clonado, se o disco souber, e sem ocupar
//! espaço com os buracos de um arquivo esparso.

use crate::fs_ops::io_error;
use crate::user_error::UserError;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::MetadataExt;
use std::sync::atomic::{AtomicBool, Ordering};

const CHUNK: usize = 1024 * 1024;

/// Copia tudo de `reader` para `writer`, que está vazio, e devolve o tamanho.
/// `on_chunk` recebe quanto avançou, contando os buracos.
pub(crate) fn copy_data(
    reader: &File,
    writer: &File,
    cancel: &AtomicBool,
    on_chunk: &mut impl FnMut(u64),
) -> Result<u64, String> {
    let meta = reader.metadata().map_err(io_error)?;
    if meta.len() > 0 && clone_data(reader, writer) {
        // O tamanho de agora: a origem pode ter crescido antes do clone.
        let size = writer.metadata().map_err(io_error)?.len();
        on_chunk(size);
        return Ok(size);
    }
    // Menos blocos que o tamanho: há buracos, ou o disco comprime.
    if meta.blocks().saturating_mul(512) < meta.len()
        && let Some(size) = copy_sparse(reader, writer, cancel, on_chunk)?
    {
        return Ok(size);
    }
    copy_up_to(u64::MAX, reader, writer, cancel, on_chunk)
}

/// No btrfs, no XFS e em outros, a cópia divide os blocos com a origem até que um dos
/// dois mude: é imediata e não ocupa espaço. Onde não dá, nada foi escrito.
fn clone_data(reader: &File, writer: &File) -> bool {
    // SAFETY: os dois descritores ficam abertos durante a chamada.
    unsafe { libc::ioctl(writer.as_raw_fd(), libc::FICLONE, reader.as_raw_fd()) == 0 }
}

/// Onde começa o próximo trecho com dados, ou o próximo buraco, a partir de `from`.
/// `None` depois do último.
fn seek_to(file: &File, from: u64, whence: libc::c_int) -> io::Result<Option<u64>> {
    let from = libc::off64_t::try_from(from).map_err(io::Error::other)?;
    // SAFETY: o descritor fica aberto durante a chamada.
    let found = unsafe { libc::lseek64(file.as_raw_fd(), from, whence) };
    match u64::try_from(found) {
        Ok(found) => Ok(Some(found)),
        Err(_) => match io::Error::last_os_error() {
            e if e.raw_os_error() == Some(libc::ENXIO) => Ok(None),
            e => Err(e),
        },
    }
}

/// Copia só os trechos com dados. `None` se o disco não diz onde eles ficam, e nada foi
/// copiado.
fn copy_sparse(
    mut reader: &File,
    mut writer: &File,
    cancel: &AtomicBool,
    on_chunk: &mut impl FnMut(u64),
) -> Result<Option<u64>, String> {
    let mut done = 0;
    loop {
        let data = match seek_to(reader, done, libc::SEEK_DATA) {
            Ok(Some(data)) => data,
            Ok(None) => break,
            Err(_) if done == 0 => {
                reader.rewind().map_err(io_error)?;
                return Ok(None);
            }
            Err(e) => return Err(io_error(e)),
        };
        // Se o arquivo encolheu neste instante, o fim dele é o que vale.
        let Some(hole) = seek_to(reader, data, libc::SEEK_HOLE).map_err(io_error)? else {
            break;
        };
        on_chunk(data - done);
        reader.seek(SeekFrom::Start(data)).map_err(io_error)?;
        writer.seek(SeekFrom::Start(data)).map_err(io_error)?;
        copy_up_to(hole - data, reader, writer, cancel, on_chunk)?;
        done = hole;
    }
    let size = reader.metadata().map_err(io_error)?.len();
    writer.set_len(size).map_err(io_error)?;
    on_chunk(size.saturating_sub(done));
    Ok(Some(size))
}

/// Copia no máximo `limit` bytes de onde os dois arquivos estão.
fn copy_up_to(
    limit: u64,
    reader: &File,
    mut writer: &File,
    cancel: &AtomicBool,
    on_chunk: &mut impl FnMut(u64),
) -> Result<u64, String> {
    let mut reader = reader.take(limit);
    let mut buf = vec![0u8; usize::try_from(limit).unwrap_or(CHUNK).min(CHUNK)];
    let mut copied = 0u64;
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(UserError::TransferCancelled.into());
        }
        let n = match reader.read(&mut buf) {
            Ok(0) => return Ok(copied),
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(io_error(e)),
        };
        writer.write_all(&buf[..n]).map_err(io_error)?;
        copied = copied.saturating_add(n as u64);
        on_chunk(n as u64);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir::TestDir;
    use std::fs;
    use std::os::unix::fs::FileExt;

    #[test]
    fn a_sparse_file_stays_sparse() {
        let d = TestDir::new("copy-sparse");
        const SIZE: u64 = 64 * 1024 * 1024;
        // Buraco no começo, no meio e no fim; dados que não cabem numa leitura só.
        let source = File::create_new(d.join("src")).unwrap();
        source.write_all_at(&[7; 5000], 8 * 1024 * 1024).unwrap();
        source
            .write_all_at(&vec![9; CHUNK + 4096], 32 * 1024 * 1024)
            .unwrap();
        source.set_len(SIZE).unwrap();
        // Sem o clone, que já guardaria os buracos.
        let reader = File::open(d.join("src")).unwrap();
        let writer = File::create_new(d.join("dst")).unwrap();
        let mut told = 0;
        let cancel = AtomicBool::new(false);
        let size = copy_sparse(&reader, &writer, &cancel, &mut |n| told += n).unwrap();
        assert_eq!((size, told), (Some(SIZE), SIZE));
        assert!(fs::read(d.join("src")).unwrap() == fs::read(d.join("dst")).unwrap());
        let used = |name: &str| fs::metadata(d.join(name)).unwrap().blocks() * 512;
        if used("src") < SIZE {
            assert!(used("dst") < SIZE / 4, "{} bytes", used("dst"));
        }
    }

    #[test]
    fn a_file_that_is_only_a_hole_keeps_its_size() {
        let d = TestDir::new("copy-hole");
        File::create_new(d.join("src"))
            .unwrap()
            .set_len(3 * CHUNK as u64)
            .unwrap();
        let reader = File::open(d.join("src")).unwrap();
        let writer = File::create_new(d.join("dst")).unwrap();
        let cancel = AtomicBool::new(false);
        let size = copy_data(&reader, &writer, &cancel, &mut |_| {}).unwrap();
        assert_eq!(size, 3 * CHUNK as u64);
        assert_eq!(writer.metadata().unwrap().len(), size);
    }

    /// Precisa de uma pasta num btrfs ou XFS, então fica fora da suíte:
    /// `CASCADE_CLONE_ROOT=pasta cargo test -- --ignored clones`
    #[test]
    #[ignore = "precisa de um disco que clone"]
    fn a_disk_that_clones_copies_at_once() {
        let root = std::env::var("CASCADE_CLONE_ROOT").expect("CASCADE_CLONE_ROOT");
        let (src, dst) = (format!("{root}/clone-src"), format!("{root}/clone-dst"));
        for path in [&src, &dst] {
            let _ = fs::remove_file(path);
        }
        fs::write(&src, vec![5; 3 * CHUNK + 10]).unwrap();
        let (reader, writer) = (File::open(&src).unwrap(), File::create_new(&dst).unwrap());
        let mut steps = Vec::new();
        let cancel = AtomicBool::new(false);
        let result = copy_data(&reader, &writer, &cancel, &mut |n| steps.push(n));
        let equal = fs::read(&src).unwrap() == fs::read(&dst).unwrap();
        for path in [&src, &dst] {
            fs::remove_file(path).unwrap();
        }
        assert_eq!(result, Ok(3 * CHUNK as u64 + 10));
        // De uma vez só: não passou pela leitura em pedaços.
        assert_eq!(steps, [3 * CHUNK as u64 + 10]);
        assert!(equal);
    }
}
