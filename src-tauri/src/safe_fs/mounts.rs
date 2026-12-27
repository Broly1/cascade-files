//! Os discos montados, onde pode haver uma Lixeira.

use std::ffi::OsString;
use std::fs;
use std::os::unix::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

/// Sistemas do kernel e do ambiente, onde ninguém guarda arquivos.
const VIRTUAL: &[&str] = &[
    "autofs",
    "binfmt_misc",
    "bpf",
    "cgroup",
    "cgroup2",
    "configfs",
    "debugfs",
    "devpts",
    "devtmpfs",
    "efivarfs",
    "fuse.gvfsd-fuse",
    "fuse.portal",
    "fusectl",
    "hugetlbfs",
    "mqueue",
    "nsfs",
    "proc",
    "pstore",
    "ramfs",
    "rpc_pipefs",
    "securityfs",
    "selinuxfs",
    "squashfs",
    "sysfs",
    "tracefs",
];

/// Um servidor que sumiu pode prender para sempre quem pergunta por um arquivo.
const NETWORK: &[&str] = &["9p", "afs", "ceph", "cifs", "ncpfs", "nfs", "nfs4", "smb3"];
const NETWORK_PATIENCE: Duration = Duration::from_millis(800);

/// Os caminhos do mountinfo trazem espaços e afins como `\040`.
fn unescape(field: &[u8]) -> PathBuf {
    let mut out = Vec::with_capacity(field.len());
    let mut rest = field;
    while let [byte, tail @ ..] = rest {
        if let [
            b'\\',
            a @ b'0'..=b'3',
            b @ b'0'..=b'7',
            c @ b'0'..=b'7',
            tail @ ..,
        ] = rest
        {
            out.push((a - b'0') * 64 + (b - b'0') * 8 + (c - b'0'));
            rest = tail;
        } else {
            out.push(*byte);
            rest = tail;
        }
    }
    OsString::from_vec(out).into()
}

/// Cada ponto de montagem de `/proc/self/mountinfo` com o seu sistema de arquivos.
fn parse(mountinfo: &[u8]) -> Vec<(PathBuf, String)> {
    let mount = |line: &[u8]| {
        let mut fields = line.split(|b| *b == b' ');
        let point = unescape(fields.nth(4)?);
        // Os campos opcionais acabam num "-", e o tipo vem logo depois.
        let kind = fields.skip_while(|field| *field != b"-").nth(1)?;
        Some((point, String::from_utf8_lossy(kind).to_string()))
    };
    mountinfo.split(|b| *b == b'\n').filter_map(mount).collect()
}

fn answers(point: &Path) -> bool {
    let (tx, rx) = mpsc::channel();
    let point = point.to_path_buf();
    std::thread::spawn(move || {
        let _ = tx.send(fs::metadata(point).is_ok());
    });
    rx.recv_timeout(NETWORK_PATIENCE).unwrap_or(false)
}

/// Onde há discos montados agora. Lido a cada vez, para notar um pendrive novo.
pub(crate) fn disks() -> Vec<PathBuf> {
    let Ok(mountinfo) = fs::read("/proc/self/mountinfo") else {
        return Vec::new();
    };
    parse(&mountinfo)
        .into_iter()
        // No Flatpak, /run/host repete as pastas do sistema.
        .filter(|(point, kind)| {
            !VIRTUAL.contains(&kind.as_str()) && !point.starts_with("/run/host")
        })
        .filter(|(point, kind)| {
            let remote = NETWORK.contains(&kind.as_str()) || kind.starts_with("fuse.");
            !remote || answers(point)
        })
        .map(|(point, _)| point)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Path, parse, unescape};

    #[test]
    fn mount_points_are_read_with_their_odd_characters() {
        let text = b"36 35 98:0 / / rw,noatime shared:1 - btrfs /dev/sda1 rw\n\
            40 36 8:17 / /run/media/me/My\\040Disk\\134x rw master:1 shared:2 - ntfs3 /dev/sdb1 rw\n\
            41 36 0:5 / /proc rw - proc proc rw\n\
            incompleta\n";
        let found = parse(text);
        let kinds: Vec<_> = found.iter().map(|(_, kind)| kind.as_str()).collect();
        assert_eq!(kinds, ["btrfs", "ntfs3", "proc"]);
        assert_eq!(found[1].0, Path::new("/run/media/me/My Disk\\x"));
        assert_eq!(unescape(b"/a\\04"), Path::new("/a\\04"));
    }
}
