use crate::fs_ops::fnv1a_hex;
use crate::preview_cache::{preview_cache_dir, prune_cache};
use flate2::Compression;
use flate2::write::ZlibEncoder;
use std::fs;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::time::UNIX_EPOCH;

fn read_u16_be(r: &mut impl Read) -> Result<u16, String> {
    let mut b = [0u8; 2];
    r.read_exact(&mut b).map_err(|e| e.to_string())?;
    Ok(u16::from_be_bytes(b))
}

fn read_u32_be(r: &mut impl Read) -> Result<u32, String> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b).map_err(|e| e.to_string())?;
    Ok(u32::from_be_bytes(b))
}

fn read_u64_be(r: &mut impl Read) -> Result<u64, String> {
    let mut b = [0u8; 8];
    r.read_exact(&mut b).map_err(|e| e.to_string())?;
    Ok(u64::from_be_bytes(b))
}

fn decode_packbits(src: &[u8], expected: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(expected);
    let mut i = 0;
    while i < src.len() && out.len() < expected {
        let n = src[i];
        i += 1;
        if n < 128 {
            let count = (n as usize + 1)
                .min(src.len().saturating_sub(i))
                .min(expected - out.len());
            out.extend_from_slice(&src[i..i + count]);
            i += n as usize + 1;
        } else if n > 128 {
            if i >= src.len() {
                break;
            }
            let count = (257 - n as usize).min(expected - out.len());
            let val = src[i];
            i += 1;
            out.resize(out.len() + count, val);
        }
    }
    if out.len() < expected {
        out.resize(expected, 0);
    }
    out
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn write_png_chunk(out: &mut Vec<u8>, tag: &[u8; 4], payload: &[u8]) {
    out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    out.extend_from_slice(tag);
    out.extend_from_slice(payload);
    let mut crc_buf = Vec::with_capacity(4 + payload.len());
    crc_buf.extend_from_slice(tag);
    crc_buf.extend_from_slice(payload);
    out.extend_from_slice(&crc32(&crc_buf).to_be_bytes());
}

fn encode_rgba_png(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, String> {
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.push(8); // bit depth
    ihdr.push(6); // RGBA
    ihdr.push(0); // compression
    ihdr.push(0); // filter
    ihdr.push(0); // interlace

    let stride = (width as usize) * 4;
    let mut enc = ZlibEncoder::new(Vec::new(), Compression::fast());
    for y in 0..(height as usize) {
        enc.write_all(&[0u8]).map_err(|e| e.to_string())?;
        enc.write_all(&rgba[y * stride..(y + 1) * stride])
            .map_err(|e| e.to_string())?;
    }
    let idat = enc.finish().map_err(|e| e.to_string())?;

    let mut png = Vec::with_capacity(64 + idat.len());
    png.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    write_png_chunk(&mut png, b"IHDR", &ihdr);
    write_png_chunk(&mut png, b"IDAT", &idat);
    write_png_chunk(&mut png, b"IEND", &[]);
    Ok(png)
}

fn downscale_rgba(rgba: &[u8], w: u32, h: u32, max_dim: u32) -> (u32, u32, Vec<u8>) {
    if w <= max_dim && h <= max_dim {
        return (w, h, rgba.to_vec());
    }
    let (dw, dh) = if w >= h {
        let dh = ((h as u64 * max_dim as u64) / w as u64).max(1) as u32;
        (max_dim, dh)
    } else {
        let dw = ((w as u64 * max_dim as u64) / h as u64).max(1) as u32;
        (dw, max_dim)
    };
    let mut out = vec![0u8; (dw as usize) * (dh as usize) * 4];
    for dy in 0..dh {
        let y0 = (dy as u64 * h as u64 / dh as u64) as usize;
        let y1 = ((dy + 1) as u64 * h as u64)
            .div_ceil(dh as u64)
            .min(h as u64) as usize;
        for dx in 0..dw {
            let x0 = (dx as u64 * w as u64 / dw as u64) as usize;
            let x1 = ((dx + 1) as u64 * w as u64)
                .div_ceil(dw as u64)
                .min(w as u64) as usize;
            let mut sum = [0u64; 4];
            let mut count = 0u64;
            for sy in y0..y1.max(y0 + 1) {
                for sx in x0..x1.max(x0 + 1) {
                    let idx = (sy * w as usize + sx) * 4;
                    sum[0] += rgba[idx] as u64;
                    sum[1] += rgba[idx + 1] as u64;
                    sum[2] += rgba[idx + 2] as u64;
                    sum[3] += rgba[idx + 3] as u64;
                    count += 1;
                }
            }
            let dst = (dy as usize * dw as usize + dx as usize) * 4;
            for c in 0..4 {
                out[dst + c] = (sum[c] / count.max(1)) as u8;
            }
        }
    }
    (dw, dh, out)
}

fn unmatte_white(c: u8, a: u8) -> u8 {
    if a == 0 {
        0
    } else if a == 255 {
        c
    } else {
        let num = (c as i32) * 255 - 255 * (255 - a as i32);
        (num / (a as i32)).clamp(0, 255) as u8
    }
}

// Os laços indexam várias planas em paralelo pela mesma posição.
#[allow(clippy::needless_range_loop)]
fn decode_composite_rgba(
    f: &mut fs::File,
    ver: u16,
    channels: u16,
    w: u32,
    h: u32,
    depth: u16,
    color_mode: u16,
) -> Result<Vec<u8>, String> {
    let px_count = (w as usize)
        .checked_mul(h as usize)
        .ok_or("Dimensões inválidas.")?;
    if w == 0 || h == 0 || px_count > 64_000_000 || channels == 0 || channels > 16 {
        return Err("Dimensões ou canais fora do limite.".into());
    }
    if !matches!(depth, 8 | 16) || !matches!(color_mode, 1 | 3 | 4) {
        return Err("Modo de cor ou profundidade não suportado.".into());
    }

    let need_ch = match color_mode {
        1 => (channels as usize).min(2),
        3 => (channels as usize).min(4),
        4 => (channels as usize).min(5),
        _ => return Err("Modo de cor não suportado.".into()),
    };

    let compression = read_u16_be(f)?;
    if !matches!(compression, 0 | 1) {
        return Err("Compressão do PSD não suportada.".into());
    }

    let bytes_per_sample = (depth / 8) as usize;
    let row_bytes = (w as usize) * bytes_per_sample;
    let mut planes = vec![vec![0u8; px_count]; need_ch];

    if compression == 0 {
        let mut row = vec![0u8; row_bytes];
        for c in 0..need_ch {
            for y in 0..(h as usize) {
                f.read_exact(&mut row).map_err(|e| e.to_string())?;
                let dst = &mut planes[c][y * (w as usize)..(y + 1) * (w as usize)];
                if bytes_per_sample == 1 {
                    dst.copy_from_slice(&row);
                } else {
                    for (x, slot) in dst.iter_mut().enumerate() {
                        *slot = row[x * 2];
                    }
                }
            }
        }
    } else {
        let total_rows = (channels as usize) * (h as usize);
        let mut counts = vec![0usize; total_rows];
        for slot in &mut counts {
            *slot = if ver == 2 {
                read_u32_be(f)? as usize
            } else {
                read_u16_be(f)? as usize
            };
        }
        let mut compressed = Vec::new();
        for c in 0..need_ch {
            for y in 0..(h as usize) {
                let len = counts[c * (h as usize) + y];
                if len > row_bytes * 2 + 128 {
                    return Err("Linha RLE inválida.".into());
                }
                compressed.resize(len, 0);
                f.read_exact(&mut compressed).map_err(|e| e.to_string())?;
                let decoded = decode_packbits(&compressed, row_bytes);
                let dst = &mut planes[c][y * (w as usize)..(y + 1) * (w as usize)];
                if bytes_per_sample == 1 {
                    dst.copy_from_slice(&decoded);
                } else {
                    for (x, slot) in dst.iter_mut().enumerate() {
                        *slot = decoded[x * 2];
                    }
                }
            }
        }
    }

    let mut rgba = vec![0u8; px_count * 4];
    match color_mode {
        3 => {
            let has_alpha = need_ch >= 4;
            for i in 0..px_count {
                let r = planes[0][i];
                let g = if need_ch > 1 { planes[1][i] } else { r };
                let b = if need_ch > 2 { planes[2][i] } else { r };
                let a = if has_alpha { planes[3][i] } else { 255 };
                let dst = i * 4;
                if has_alpha {
                    rgba[dst] = unmatte_white(r, a);
                    rgba[dst + 1] = unmatte_white(g, a);
                    rgba[dst + 2] = unmatte_white(b, a);
                    rgba[dst + 3] = a;
                } else {
                    rgba[dst] = r;
                    rgba[dst + 1] = g;
                    rgba[dst + 2] = b;
                    rgba[dst + 3] = 255;
                }
            }
        }
        1 => {
            let has_alpha = need_ch >= 2;
            for i in 0..px_count {
                let v = planes[0][i];
                let a = if has_alpha { planes[1][i] } else { 255 };
                let dst = i * 4;
                rgba[dst] = v;
                rgba[dst + 1] = v;
                rgba[dst + 2] = v;
                rgba[dst + 3] = a;
            }
        }
        4 => {
            let has_alpha = need_ch >= 5;
            for i in 0..px_count {
                let c = planes[0][i] as u32;
                let m = if need_ch > 1 {
                    planes[1][i] as u32
                } else {
                    255
                };
                let y = if need_ch > 2 {
                    planes[2][i] as u32
                } else {
                    255
                };
                let k = if need_ch > 3 {
                    planes[3][i] as u32
                } else {
                    255
                };
                let a = if has_alpha { planes[4][i] } else { 255 };
                let dst = i * 4;
                rgba[dst] = ((c * k) / 255) as u8;
                rgba[dst + 1] = ((m * k) / 255) as u8;
                rgba[dst + 2] = ((y * k) / 255) as u8;
                rgba[dst + 3] = a;
            }
        }
        _ => {}
    }

    Ok(rgba)
}

pub fn render_psd_preview_cached(path: &Path, max_dim: u32) -> Result<(String, u32, u32), String> {
    let meta = fs::metadata(path).map_err(|e| e.to_string())?;
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let mut f = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut sig = [0u8; 4];
    f.read_exact(&mut sig).map_err(|e| e.to_string())?;
    if &sig != b"8BPS" {
        return Err("Arquivo PSD inválido.".into());
    }
    let ver = read_u16_be(&mut f)?;
    if !matches!(ver, 1 | 2) {
        return Err("Versão de PSD não suportada.".into());
    }
    f.seek(SeekFrom::Current(6)).map_err(|e| e.to_string())?;
    let channels = read_u16_be(&mut f)?;
    let height = read_u32_be(&mut f)?;
    let width = read_u32_be(&mut f)?;
    let depth = read_u16_be(&mut f)?;
    let color_mode = read_u16_be(&mut f)?;

    let key = format!("{}|{}|{}|{}", path.display(), mtime, meta.len(), max_dim);
    let dir = preview_cache_dir()?;
    let stem = format!("psd_{}", fnv1a_hex(&key));
    let out_png = dir.join(format!("{stem}.png"));
    if out_png.exists() {
        return Ok((out_png.to_string_lossy().to_string(), width, height));
    }
    let out_jpg = dir.join(format!("{stem}.jpg"));
    if out_jpg.exists() {
        return Ok((out_jpg.to_string_lossy().to_string(), width, height));
    }

    let cm_len = read_u32_be(&mut f)? as i64;
    f.seek(SeekFrom::Current(cm_len))
        .map_err(|e| e.to_string())?;

    let ir_len = read_u32_be(&mut f)? as u64;
    let ir_start = f.stream_position().map_err(|e| e.to_string())?;
    let ir_end = ir_start + ir_len;
    let mut thumb_jpeg: Option<Vec<u8>> = None;
    while f.stream_position().map_err(|e| e.to_string())? + 12 <= ir_end {
        let mut rsig = [0u8; 4];
        if f.read_exact(&mut rsig).is_err() || &rsig != b"8BIM" {
            break;
        }
        let rid = read_u16_be(&mut f)?;
        let mut nlen_buf = [0u8; 1];
        f.read_exact(&mut nlen_buf).map_err(|e| e.to_string())?;
        let nlen = nlen_buf[0] as i64;
        let name_pad = if (nlen + 1) % 2 != 0 { 1 } else { 0 };
        f.seek(SeekFrom::Current(nlen + name_pad))
            .map_err(|e| e.to_string())?;
        let dlen = read_u32_be(&mut f)? as usize;
        if (rid == 1036 || rid == 1033) && dlen > 28 && dlen <= 8 * 1024 * 1024 {
            let mut data = vec![0u8; dlen];
            f.read_exact(&mut data).map_err(|e| e.to_string())?;
            let fmt = u32::from_be_bytes([data[0], data[1], data[2], data[3]]);
            if fmt == 1
                && let Some(pos) = data[28..].windows(2).position(|w| w == [0xFF, 0xD8])
            {
                thumb_jpeg = Some(data[28 + pos..].to_vec());
            }
        } else {
            f.seek(SeekFrom::Current(dlen as i64))
                .map_err(|e| e.to_string())?;
        }
        if !dlen.is_multiple_of(2) {
            f.seek(SeekFrom::Current(1)).map_err(|e| e.to_string())?;
        }
    }
    f.seek(SeekFrom::Start(ir_end)).map_err(|e| e.to_string())?;

    let lm_len = if ver == 2 {
        read_u64_be(&mut f)? as i64
    } else {
        read_u32_be(&mut f)? as i64
    };
    f.seek(SeekFrom::Current(lm_len))
        .map_err(|e| e.to_string())?;

    if let Ok(rgba) = decode_composite_rgba(&mut f, ver, channels, width, height, depth, color_mode)
    {
        let (dw, dh, scaled) = downscale_rgba(&rgba, width, height, max_dim);
        let png = encode_rgba_png(dw, dh, &scaled)?;
        fs::write(&out_png, png).map_err(|e| e.to_string())?;
        prune_cache(&dir, 120);
        return Ok((out_png.to_string_lossy().to_string(), width, height));
    }

    if let Some(jpg) = thumb_jpeg {
        fs::write(&out_jpg, jpg).map_err(|e| e.to_string())?;
        prune_cache(&dir, 120);
        return Ok((out_jpg.to_string_lossy().to_string(), width, height));
    }

    Err("Não foi possível gerar pré-visualização deste PSD.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn packbits_literal(bytes: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(1 + bytes.len());
        out.push((bytes.len() - 1) as u8);
        out.extend_from_slice(bytes);
        out
    }

    #[test]
    fn decode_synthetic_rle_rgba_psd() {
        let d = std::env::temp_dir().join(format!("cascade-psd-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        let psd_path = d.join("sample.psd");

        // 4x2 RGBA PSD (ver=1, ch=4, h=2, w=4, depth=8, mode=3)
        let mut buf = Vec::new();
        buf.extend_from_slice(b"8BPS");
        buf.extend_from_slice(&1u16.to_be_bytes());
        buf.extend_from_slice(&[0u8; 6]);
        buf.extend_from_slice(&4u16.to_be_bytes());
        buf.extend_from_slice(&2u32.to_be_bytes());
        buf.extend_from_slice(&4u32.to_be_bytes());
        buf.extend_from_slice(&8u16.to_be_bytes());
        buf.extend_from_slice(&3u16.to_be_bytes());
        buf.extend_from_slice(&0u32.to_be_bytes()); // color mode len
        buf.extend_from_slice(&0u32.to_be_bytes()); // image resources len
        buf.extend_from_slice(&0u32.to_be_bytes()); // layer/mask len
        buf.extend_from_slice(&1u16.to_be_bytes()); // RLE compression

        let rows: [[u8; 4]; 8] = [
            [255, 255, 10, 20],   // R row 0 (transparent white-matted + opaque blue)
            [255, 10, 20, 30],    // R row 1
            [255, 255, 30, 40],   // G row 0
            [255, 40, 50, 60],    // G row 1
            [255, 255, 200, 210], // B row 0
            [255, 220, 230, 240], // B row 1
            [0, 0, 255, 255],     // A row 0
            [0, 255, 255, 255],   // A row 1
        ];
        let encoded: Vec<Vec<u8>> = rows.iter().map(|r| packbits_literal(r)).collect();
        for r in &encoded {
            buf.extend_from_slice(&(r.len() as u16).to_be_bytes());
        }
        for r in &encoded {
            buf.extend_from_slice(r);
        }
        fs::write(&psd_path, &buf).unwrap();

        let (png_path, w, h) = render_psd_preview_cached(&psd_path, 1600).unwrap();
        assert_eq!((w, h), (4, 2));
        let png_bytes = fs::read(&png_path).unwrap();
        assert!(png_bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert_eq!(
            crate::fs_ops::read_image_dimensions(Path::new(&png_path)),
            Some((4, 2))
        );

        let _ = fs::remove_file(&png_path);
        let _ = fs::remove_dir_all(&d);
    }
}
