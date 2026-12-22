use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader, ErrorKind, Read, Seek, SeekFrom, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

struct MediaRegistry {
    by_id: HashMap<String, PathBuf>,
    order: Vec<String>,
}

struct MediaServer {
    port: u16,
    token: String,
    registry: Arc<Mutex<MediaRegistry>>,
    next_id: AtomicU64,
}

static SERVER: OnceLock<Option<MediaServer>> = OnceLock::new();

/// O pedido vem do nosso próprio leitor de mídia: a linha e os cabeçalhos são curtos.
const MAX_REQUEST_BYTES: u64 = 16 * 1024;
/// Um vídeo pausado segura a conexão, então o limite é folgado.
const MAX_CLIENTS: usize = 64;
/// Prazo para o pedido inteiro chegar.
const HEADER_TIMEOUT: Duration = Duration::from_secs(5);

/// Uma vaga entre as conexões simultâneas, devolvida ao sair de escopo.
struct ClientSlot(Arc<AtomicUsize>);

impl ClientSlot {
    fn take(clients: &Arc<AtomicUsize>) -> Option<Self> {
        // Conta primeiro e desfaz se passou do limite.
        if clients.fetch_add(1, Ordering::SeqCst) >= MAX_CLIENTS {
            clients.fetch_sub(1, Ordering::SeqCst);
            return None;
        }
        Some(Self(Arc::clone(clients)))
    }
}

impl Drop for ClientSlot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Sem aleatoriedade não há token, e sem token não há servidor.
fn generate_token() -> Option<String> {
    let mut buf = [0u8; 16];
    File::open("/dev/urandom").ok()?.read_exact(&mut buf).ok()?;
    Some(buf.iter().map(|b| format!("{b:02x}")).collect())
}

/// Lê até um prazo total: um byte de tempos em tempos não segura a vaga.
struct Deadline {
    stream: TcpStream,
    until: Instant,
}

impl Read for Deadline {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let left = self.until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(std::io::ErrorKind::TimedOut.into());
        }
        self.stream.set_read_timeout(Some(left))?;
        self.stream.read(buf)
    }
}

fn content_type_for_ext(ext: &str) -> &'static str {
    match ext {
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        "mov" => "video/quicktime",
        "avi" => "video/x-msvideo",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "flac" => "audio/flac",
        "ogg" => "audio/ogg",
        "m4a" => "audio/mp4",
        "opus" => "audio/opus",
        "aac" => "audio/aac",
        _ => "application/octet-stream",
    }
}

fn parse_range_header(header: &str, total_len: u64) -> Option<(u64, u64)> {
    let spec = header.trim().strip_prefix("bytes=")?;
    let spec = spec.split(',').next()?.trim();
    let (start_s, end_s) = spec.split_once('-')?;
    if total_len == 0 {
        return None;
    }
    if start_s.is_empty() {
        let suffix: u64 = end_s.trim().parse().ok()?;
        if suffix == 0 {
            return None;
        }
        let start = total_len.saturating_sub(suffix);
        return Some((start, total_len - 1));
    }
    let start: u64 = start_s.trim().parse().ok()?;
    if start >= total_len {
        return None;
    }
    let end = if end_s.trim().is_empty() {
        total_len - 1
    } else {
        let parsed: u64 = end_s.trim().parse().ok()?;
        parsed.min(total_len - 1)
    };
    if end < start {
        return None;
    }
    Some((start, end))
}

fn send_status(stream: &mut TcpStream, status: &str) {
    let msg = format!("HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    let _ = stream.write_all(msg.as_bytes());
}

fn handle_client(
    mut stream: TcpStream,
    expected_token: &str,
    registry: &Arc<Mutex<MediaRegistry>>,
) {
    let mut reader = match stream.try_clone() {
        Ok(stream) => {
            let until = Instant::now() + HEADER_TIMEOUT;
            BufReader::new(Deadline { stream, until }.take(MAX_REQUEST_BYTES))
        }
        Err(_) => return,
    };

    let mut request_line = String::new();
    if reader.read_line(&mut request_line).unwrap_or(0) == 0 {
        return;
    }
    let parts: Vec<&str> = request_line.split_whitespace().collect();
    if parts.len() < 2 {
        send_status(&mut stream, "400 Bad Request");
        return;
    }
    let method = parts[0];
    if method != "GET" && method != "HEAD" {
        send_status(&mut stream, "405 Method Not Allowed");
        return;
    }

    let raw_target = parts[1].split('?').next().unwrap_or("");
    let mut range_val: Option<String> = None;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            // Terminou sem a linha vazia: passou do limite, ou a conexão caiu.
            send_status(&mut stream, "431 Request Header Fields Too Large");
            return;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            break;
        }
        if let Some((k, v)) = trimmed.split_once(':')
            && k.trim().eq_ignore_ascii_case("range")
        {
            range_val = Some(v.trim().to_string());
        }
    }

    let Some(rest) = raw_target.strip_prefix("/m/") else {
        send_status(&mut stream, "404 Not Found");
        return;
    };
    let Some((tok, id_with_ext)) = rest.split_once('/') else {
        send_status(&mut stream, "404 Not Found");
        return;
    };
    if tok != expected_token {
        send_status(&mut stream, "404 Not Found");
        return;
    }
    let id_key = id_with_ext
        .split('.')
        .next()
        .unwrap_or(id_with_ext)
        .to_string();

    let file_path = {
        let guard = match registry.lock() {
            Ok(g) => g,
            Err(_) => {
                send_status(&mut stream, "500 Internal Server Error");
                return;
            }
        };
        guard.by_id.get(&id_key).cloned()
    };

    let Some(path) = file_path else {
        send_status(&mut stream, "404 Not Found");
        return;
    };

    let mut file = match File::open(&path) {
        Ok(f) => f,
        Err(_) => {
            send_status(&mut stream, "404 Not Found");
            return;
        }
    };
    let total_len = match file.metadata() {
        Ok(m) => m.len(),
        Err(_) => {
            send_status(&mut stream, "500 Internal Server Error");
            return;
        }
    };
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    let ctype = content_type_for_ext(&ext);

    let (status_line, start, end, content_range_hdr) = if let Some(ref rh) = range_val {
        if let Some((s, e)) = parse_range_header(rh, total_len) {
            (
                "HTTP/1.1 206 Partial Content",
                s,
                e,
                Some(format!("Content-Range: bytes {s}-{e}/{total_len}\r\n")),
            )
        } else {
            let hdr = format!(
                "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{total_len}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            );
            let _ = stream.write_all(hdr.as_bytes());
            return;
        }
    } else if total_len == 0 {
        ("HTTP/1.1 200 OK", 0, 0, None)
    } else {
        ("HTTP/1.1 200 OK", 0, total_len - 1, None)
    };

    let content_len = if total_len == 0 { 0 } else { end - start + 1 };
    let mut header = format!(
        "{status_line}\r\nContent-Type: {ctype}\r\nAccept-Ranges: bytes\r\nContent-Length: {content_len}\r\nCache-Control: no-store\r\nConnection: close\r\n"
    );
    if let Some(cr) = content_range_hdr {
        header.push_str(&cr);
    }
    header.push_str("\r\n");

    if let Err(e) = stream.write_all(header.as_bytes()) {
        if matches!(e.kind(), ErrorKind::BrokenPipe | ErrorKind::ConnectionReset) {
            return;
        }
        return;
    }

    if method == "HEAD" || content_len == 0 {
        return;
    }

    if file.seek(SeekFrom::Start(start)).is_err() {
        return;
    }

    let mut remaining = content_len;
    let mut buf = [0u8; 64 * 1024];
    while remaining > 0 {
        let to_read = (remaining as usize).min(buf.len());
        let n = match file.read(&mut buf[..to_read]) {
            Ok(0) => break,
            Ok(n) => n,
            Err(_) => break,
        };
        if let Err(e) = stream.write_all(&buf[..n]) {
            if matches!(e.kind(), ErrorKind::BrokenPipe | ErrorKind::ConnectionReset) {
                break;
            }
            break;
        }
        remaining -= n as u64;
    }
}

fn start_server() -> Option<MediaServer> {
    let listener = TcpListener::bind("127.0.0.1:0").ok()?;
    let port = listener.local_addr().ok()?.port();
    let token = generate_token()?;
    let registry = Arc::new(Mutex::new(MediaRegistry {
        by_id: HashMap::new(),
        order: Vec::new(),
    }));

    let srv_token = token.clone();
    let srv_reg = Arc::clone(&registry);
    std::thread::Builder::new()
        .name("cascade-media-http".into())
        .spawn(move || {
            let clients = Arc::new(AtomicUsize::new(0));
            for conn in listener.incoming() {
                let Ok(mut stream) = conn else { continue };
                let Some(slot) = ClientSlot::take(&clients) else {
                    send_status(&mut stream, "503 Service Unavailable");
                    continue;
                };
                let tok = srv_token.clone();
                let reg = Arc::clone(&srv_reg);
                std::thread::spawn(move || {
                    let _slot = slot;
                    handle_client(stream, &tok, &reg);
                });
            }
        })
        .ok()?;

    Some(MediaServer {
        port,
        token,
        registry,
        next_id: AtomicU64::new(1),
    })
}

fn get_server() -> Option<&'static MediaServer> {
    SERVER.get_or_init(start_server).as_ref()
}

pub fn register_media(path: &Path) -> Option<String> {
    let srv = get_server()?;
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .filter(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric()));

    let id = {
        let mut guard = srv.registry.lock().ok()?;
        if let Some(existing_id) = guard
            .by_id
            .iter()
            .find_map(|(k, v)| if v == path { Some(k.clone()) } else { None })
        {
            existing_id
        } else {
            if guard.order.len() >= 64 {
                let oldest = guard.order.remove(0);
                guard.by_id.remove(&oldest);
            }
            let new_id = srv.next_id.fetch_add(1, Ordering::Relaxed).to_string();
            guard.by_id.insert(new_id.clone(), path.to_path_buf());
            guard.order.push(new_id.clone());
            new_id
        }
    };

    Some(match ext {
        Some(e) => format!("http://127.0.0.1:{}/m/{}/{}.{}", srv.port, srv.token, id, e),
        None => format!("http://127.0.0.1:{}/m/{}/{}", srv.port, srv.token, id),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn http_get(url: &str, range: Option<&str>) -> (String, Vec<u8>) {
        let stripped = url.strip_prefix("http://").unwrap();
        let (addr, path) = stripped.split_once('/').unwrap();
        let mut stream = TcpStream::connect(addr).unwrap();
        let mut req = format!("GET /{path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n");
        if let Some(r) = range {
            req.push_str(&format!("Range: {r}\r\n"));
        }
        req.push_str("\r\n");
        stream.write_all(req.as_bytes()).unwrap();
        let mut raw = Vec::new();
        stream.read_to_end(&mut raw).unwrap();
        let split = raw
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .expect("HTTP header separator missing");
        let headers = String::from_utf8_lossy(&raw[..split]).to_string();
        let body = raw[split + 4..].to_vec();
        (headers, body)
    }

    #[test]
    fn media_server_serves_full_and_range_requests() {
        let tmp =
            std::env::temp_dir().join(format!("cascade-media-test-{}.mp4", std::process::id()));
        let payload = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";
        std::fs::write(&tmp, payload).unwrap();

        let url = register_media(&tmp).expect("server should start and return url");
        let (h_full, b_full) = http_get(&url, None);
        assert!(
            h_full.starts_with("HTTP/1.1 200 OK"),
            "unexpected header: {h_full}"
        );
        assert!(
            h_full.contains("Content-Type: video/mp4"),
            "missing video/mp4: {h_full}"
        );
        assert_eq!(b_full, payload);

        let (h_part, b_part) = http_get(&url, Some("bytes=4-11"));
        assert!(
            h_part.starts_with("HTTP/1.1 206 Partial Content"),
            "unexpected 206 header: {h_part}"
        );
        assert!(
            h_part.contains("Content-Range: bytes 4-11/36"),
            "missing Content-Range: {h_part}"
        );
        assert_eq!(b_part, &payload[4..=11]);

        let bad_url = url.replace("/m/", "/m/invalidtoken");
        let (h_bad, _) = http_get(&bad_url, None);
        assert!(
            h_bad.starts_with("HTTP/1.1 404 Not Found"),
            "expected 404: {h_bad}"
        );

        let _ = std::fs::remove_file(&tmp);
    }

    #[test]
    fn an_endless_header_is_cut_off() {
        let srv = get_server().unwrap();
        let mut stream = TcpStream::connect(("127.0.0.1", srv.port)).unwrap();
        let _ = stream.write_all(b"GET /m/x/1 HTTP/1.1\r\nX: ");
        // O servidor pode fechar antes do fim: parar de ler é o que se quer.
        let _ = stream.write_all(&vec![b'a'; MAX_REQUEST_BYTES as usize]);
        let mut reply = Vec::new();
        let _ = stream.read_to_end(&mut reply);
        assert!(reply.is_empty() || reply.starts_with(b"HTTP/1.1 431"));
    }

    #[test]
    fn connections_are_limited_and_given_back() {
        let clients = Arc::new(AtomicUsize::new(0));
        let mut slots: Vec<_> = (0..MAX_CLIENTS)
            .map(|_| ClientSlot::take(&clients).unwrap())
            .collect();
        assert!(ClientSlot::take(&clients).is_none());
        slots.pop();
        assert!(ClientSlot::take(&clients).is_some());
    }
}
