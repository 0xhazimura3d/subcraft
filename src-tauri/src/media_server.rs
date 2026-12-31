//! Localhost-only HTTP/1.1 byte-range streaming server for local audio/video playback.
//!
//! Why: On Linux WebKitGTK (Tauri v2), HTML5 `<video>`/`<audio>` seeking over the custom
//! `asset://` URI scheme frequently stalls, resets to 0, or triggers `MEDIA_ERR_*` because
//! WebKitGTK's custom-scheme handler drops or mishandles HTTP `Range` requests. Serving
//! explicitly allowlisted media files over `http://127.0.0.1:<ephemeral-port>` with proper
//! `Accept-Ranges: bytes` and `206 Partial Content` responses makes seeking instant and
//! reliable across Linux, Windows, and macOS.

use std::collections::HashMap;
use std::io::SeekFrom;
use std::net::TcpListener as StdTcpListener;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::Duration;
use tokio::fs::File;
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

const MAX_HEADER_BYTES: usize = 16 * 1024;

pub struct MediaServer {
    port: u16,
    token: String,
    files: Arc<RwLock<HashMap<String, PathBuf>>>,
    reverse: Arc<RwLock<HashMap<PathBuf, String>>>,
}

impl MediaServer {
    /// Bind on `127.0.0.1:0` synchronously so the port is immediately available,
    /// then spawn the async Tokio accept loop.
    pub fn start() -> Result<Self, String> {
        let std_listener = StdTcpListener::bind("127.0.0.1:0")
            .map_err(|e| format!("Failed to bind local media server: {e}"))?;
        let port = std_listener
            .local_addr()
            .map_err(|e| format!("Failed to read media server port: {e}"))?
            .port();
        std_listener
            .set_nonblocking(true)
            .map_err(|e| format!("Failed to configure media server socket: {e}"))?;

        let token = uuid::Uuid::new_v4().simple().to_string();
        let files: Arc<RwLock<HashMap<String, PathBuf>>> = Arc::new(RwLock::new(HashMap::new()));
        let reverse: Arc<RwLock<HashMap<PathBuf, String>>> = Arc::new(RwLock::new(HashMap::new()));

        let token_clone = token.clone();
        let files_clone = Arc::clone(&files);

        tauri::async_runtime::spawn(async move {
            let Ok(listener) = TcpListener::from_std(std_listener) else {
                return;
            };
            loop {
                match listener.accept().await {
                    Ok((stream, _addr)) => {
                        let tok = token_clone.clone();
                        let map = Arc::clone(&files_clone);
                        tauri::async_runtime::spawn(async move {
                            let _ = handle_connection(stream, &tok, &map).await;
                        });
                    }
                    Err(_) => {
                        tokio::time::sleep(Duration::from_millis(20)).await;
                    }
                }
            }
        });

        Ok(Self {
            port,
            token,
            files,
            reverse,
        })
    }

    /// Allowlist a local media file and return its localhost HTTP streaming URL.
    pub fn register_file(&self, path: &Path) -> Option<String> {
        if !path.is_file() {
            return None;
        }
        let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        let ext = sanitize_ext(canonical.extension().and_then(|e| e.to_str()));

        let id = {
            if let Ok(rev) = self.reverse.read() {
                if let Some(existing) = rev.get(&canonical) {
                    return Some(self.build_url(existing, &ext));
                }
            }
            let new_id = uuid::Uuid::new_v4().simple().to_string();
            if let Ok(mut map) = self.files.write() {
                map.insert(new_id.clone(), canonical.clone());
            }
            if let Ok(mut rev) = self.reverse.write() {
                rev.insert(canonical, new_id.clone());
            }
            new_id
        };

        Some(self.build_url(&id, &ext))
    }

    fn build_url(&self, id: &str, ext: &str) -> String {
        if ext.is_empty() {
            format!("http://127.0.0.1:{}/media/{}/{}", self.port, self.token, id)
        } else {
            format!(
                "http://127.0.0.1:{}/media/{}/{}.{}",
                self.port, self.token, id, ext
            )
        }
    }
}

fn sanitize_ext(ext: Option<&str>) -> String {
    ext.unwrap_or("")
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(10)
        .collect::<String>()
        .to_ascii_lowercase()
}

fn mime_type_for_path(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "mp4" | "m4v" => "video/mp4",
        "mov" => "video/quicktime",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        "avi" => "video/x-msvideo",
        "flv" => "video/x-flv",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "m4a" => "audio/mp4",
        "aac" => "audio/aac",
        "ogg" | "oga" => "audio/ogg",
        "opus" => "audio/opus",
        "flac" => "audio/flac",
        "wma" => "audio/x-ms-wma",
        _ => "application/octet-stream",
    }
}

/// Parse an HTTP `Range: bytes=...` header into an inclusive `(start, end)` byte range.
/// Returns `Ok(Some((start, end)))` for a valid range, `Ok(None)` if not a byte range,
/// or `Err(())` for an unsatisfiable range (416).
#[allow(clippy::result_unit_err)]
pub fn parse_byte_range(header_val: &str, file_len: u64) -> Result<Option<(u64, u64)>, ()> {
    if file_len == 0 {
        return Err(());
    }
    let trimmed = header_val.trim();
    let Some(rest) = trimmed.strip_prefix("bytes=") else {
        return Ok(None);
    };
    // Only take the first range specifier if multiple are sent
    let first = rest.split(',').next().unwrap_or("").trim();
    let Some((start_str, end_str)) = first.split_once('-') else {
        return Err(());
    };

    let start_str = start_str.trim();
    let end_str = end_str.trim();

    if start_str.is_empty() {
        // Suffix byte range: bytes=-N
        let suffix: u64 = end_str.parse().map_err(|_| ())?;
        if suffix == 0 {
            return Err(());
        }
        let start = file_len.saturating_sub(suffix);
        return Ok(Some((start, file_len - 1)));
    }

    let start: u64 = start_str.parse().map_err(|_| ())?;
    if start >= file_len {
        return Err(());
    }

    let end = if end_str.is_empty() {
        file_len - 1
    } else {
        let parsed_end: u64 = end_str.parse().map_err(|_| ())?;
        if parsed_end < start {
            return Err(());
        }
        parsed_end.min(file_len - 1)
    };

    Ok(Some((start, end)))
}

async fn write_simple_response(
    stream: &mut TcpStream,
    status: &str,
    extra_headers: &str,
) -> std::io::Result<()> {
    let resp = format!(
        "HTTP/1.1 {status}\r\n\
         Access-Control-Allow-Origin: *\r\n\
         Access-Control-Allow-Methods: GET, HEAD, OPTIONS\r\n\
         Access-Control-Allow-Headers: Range\r\n\
         Access-Control-Expose-Headers: Content-Range, Content-Length, Accept-Ranges\r\n\
         {extra_headers}\
         Content-Length: 0\r\n\
         Connection: close\r\n\r\n"
    );
    stream.write_all(resp.as_bytes()).await
}

async fn handle_connection(
    mut stream: TcpStream,
    expected_token: &str,
    files: &Arc<RwLock<HashMap<String, PathBuf>>>,
) -> std::io::Result<()> {
    let _ = stream.set_nodelay(true);

    // Read HTTP request headers up to \r\n\r\n
    let mut buf = Vec::with_capacity(1024);
    let mut chunk = [0u8; 1024];
    let header_end = loop {
        let read_res =
            tokio::time::timeout(Duration::from_secs(10), stream.read(&mut chunk)).await;
        let n = match read_res {
            Ok(Ok(0)) | Err(_) => return Ok(()),
            Ok(Ok(n)) => n,
            Ok(Err(_)) => return Ok(()),
        };
        buf.extend_from_slice(&chunk[..n]);
        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos;
        }
        if buf.len() >= MAX_HEADER_BYTES {
            let _ = write_simple_response(&mut stream, "431 Request Header Fields Too Large", "").await;
            return Ok(());
        }
    };

    let header_str = String::from_utf8_lossy(&buf[..header_end]);
    let mut lines = header_str.lines();
    let Some(req_line) = lines.next() else {
        return Ok(());
    };

    let mut parts = req_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let raw_target = parts.next().unwrap_or("");

    if method == "OPTIONS" {
        let _ = write_simple_response(&mut stream, "204 No Content", "").await;
        return Ok(());
    }
    if method != "GET" && method != "HEAD" {
        let _ = write_simple_response(&mut stream, "405 Method Not Allowed", "").await;
        return Ok(());
    }

    let mut range_header: Option<String> = None;
    for line in lines {
        if let Some((name, val)) = line.split_once(':') {
            if name.trim().eq_ignore_ascii_case("range") {
                range_header = Some(val.trim().to_string());
            }
        }
    }

    // Parse `/media/<token>/<id>[.<ext>]`
    let path_only = raw_target.split('?').next().unwrap_or("");
    let mut segs = path_only.trim_start_matches('/').split('/');
    let prefix = segs.next().unwrap_or("");
    let req_token = segs.next().unwrap_or("");
    let item_seg = segs.next().unwrap_or("");

    if prefix != "media" || req_token != expected_token || item_seg.is_empty() || segs.next().is_some()
    {
        let _ = write_simple_response(&mut stream, "403 Forbidden", "").await;
        return Ok(());
    }

    let id = item_seg.split('.').next().unwrap_or("");
    let file_path = {
        let Ok(guard) = files.read() else {
            let _ = write_simple_response(&mut stream, "500 Internal Server Error", "").await;
            return Ok(());
        };
        guard.get(id).cloned()
    };

    let Some(file_path) = file_path else {
        let _ = write_simple_response(&mut stream, "404 Not Found", "").await;
        return Ok(());
    };

    let mut file = match File::open(&file_path).await {
        Ok(f) => f,
        Err(_) => {
            let _ = write_simple_response(&mut stream, "404 Not Found", "").await;
            return Ok(());
        }
    };
    let file_len = match file.metadata().await {
        Ok(m) => m.len(),
        Err(_) => {
            let _ = write_simple_response(&mut stream, "500 Internal Server Error", "").await;
            return Ok(());
        }
    };

    let mime = mime_type_for_path(&file_path);

    let (status_line, start, content_len, content_range_hdr) = if let Some(ref rh) = range_header {
        match parse_byte_range(rh, file_len) {
            Ok(Some((s, e))) => {
                let len = e - s + 1;
                (
                    "206 Partial Content",
                    s,
                    len,
                    format!("Content-Range: bytes {s}-{e}/{file_len}\r\n"),
                )
            }
            Ok(None) => ("200 OK", 0, file_len, String::new()),
            Err(()) => {
                let hdr = format!("Content-Range: bytes */{file_len}\r\n");
                let _ = write_simple_response(&mut stream, "416 Range Not Satisfiable", &hdr).await;
                return Ok(());
            }
        }
    } else {
        ("200 OK", 0, file_len, String::new())
    };

    let resp_headers = format!(
        "HTTP/1.1 {status_line}\r\n\
         Content-Type: {mime}\r\n\
         Accept-Ranges: bytes\r\n\
         {content_range_hdr}\
         Content-Length: {content_len}\r\n\
         Access-Control-Allow-Origin: *\r\n\
         Access-Control-Expose-Headers: Content-Range, Content-Length, Accept-Ranges\r\n\
         Cache-Control: no-store\r\n\
         Connection: close\r\n\r\n"
    );

    if stream.write_all(resp_headers.as_bytes()).await.is_err() {
        return Ok(());
    }

    if method == "HEAD" || content_len == 0 {
        let _ = stream.flush().await;
        return Ok(());
    }

    if start > 0 && file.seek(SeekFrom::Start(start)).await.is_err() {
        return Ok(());
    }

    let mut limited = file.take(content_len);
    // Stream in 64 KiB chunks; client disconnects on fast seeks are normal and ignored
    let mut io_buf = vec![0u8; 64 * 1024];
    loop {
        let n = match limited.read(&mut io_buf).await {
            Ok(0) => break,
            Ok(n) => n,
            Err(_) => break,
        };
        if stream.write_all(&io_buf[..n]).await.is_err() {
            break;
        }
    }
    let _ = stream.flush().await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_and_invalid_byte_ranges() {
        assert_eq!(parse_byte_range("bytes=0-99", 1000), Ok(Some((0, 99))));
        assert_eq!(parse_byte_range("bytes=500-", 1000), Ok(Some((500, 999))));
        assert_eq!(parse_byte_range("bytes=500-5000", 1000), Ok(Some((500, 999))));
        assert_eq!(parse_byte_range("bytes=-200", 1000), Ok(Some((800, 999))));
        assert_eq!(parse_byte_range("bytes=-5000", 1000), Ok(Some((0, 999))));
        assert_eq!(parse_byte_range("bytes=1000-", 1000), Err(()));
        assert_eq!(parse_byte_range("bytes=200-100", 1000), Err(()));
        assert_eq!(parse_byte_range("bytes=0-0", 0), Err(()));
    }

    #[tokio::test]
    async fn serves_http_range_requests_and_enforces_token() {
        let tmp_file = std::env::temp_dir().join(format!(
            "subcraft_range_test_{}.mp3",
            uuid::Uuid::new_v4().simple()
        ));
        let payload: Vec<u8> = (0..1024).map(|i| (i % 251) as u8).collect();
        std::fs::write(&tmp_file, &payload).unwrap();

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let token = "testtoken123".to_string();
        let files: Arc<RwLock<HashMap<String, PathBuf>>> = Arc::new(RwLock::new(HashMap::new()));
        files.write().unwrap().insert("item1".to_string(), tmp_file.clone());

        let tok_srv = token.clone();
        let files_srv = Arc::clone(&files);
        let srv = tokio::spawn(async move {
            for _ in 0..3 {
                let (stream, _) = listener.accept().await.unwrap();
                let t = tok_srv.clone();
                let f = Arc::clone(&files_srv);
                tokio::spawn(async move {
                    let _ = handle_connection(stream, &t, &f).await;
                });
            }
        });

        // 1. Mid-file 206 Partial Content
        {
            let mut client = TcpStream::connect(addr).await.unwrap();
            client
                .write_all(
                    b"GET /media/testtoken123/item1.mp3 HTTP/1.1\r\nHost: 127.0.0.1\r\nRange: bytes=256-355\r\n\r\n",
                )
                .await
                .unwrap();
            let mut resp = Vec::new();
            client.read_to_end(&mut resp).await.unwrap();
            let split = resp.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
            let headers = String::from_utf8_lossy(&resp[..split]);
            let body = &resp[split + 4..];
            assert!(headers.starts_with("HTTP/1.1 206 Partial Content"));
            assert!(headers.contains("Content-Range: bytes 256-355/1024"));
            assert!(headers.contains("Content-Length: 100"));
            assert!(headers.contains("Content-Type: audio/mpeg"));
            assert_eq!(body, &payload[256..356]);
        }

        // 2. Wrong token -> 403 Forbidden
        {
            let mut client = TcpStream::connect(addr).await.unwrap();
            client
                .write_all(b"GET /media/wrongtoken/item1.mp3 HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n")
                .await
                .unwrap();
            let mut resp = String::new();
            client.read_to_string(&mut resp).await.unwrap();
            assert!(resp.starts_with("HTTP/1.1 403 Forbidden"));
        }

        // 3. Unsatisfiable range -> 416
        {
            let mut client = TcpStream::connect(addr).await.unwrap();
            client
                .write_all(
                    b"GET /media/testtoken123/item1.mp3 HTTP/1.1\r\nHost: 127.0.0.1\r\nRange: bytes=9999-\r\n\r\n",
                )
                .await
                .unwrap();
            let mut resp = String::new();
            client.read_to_string(&mut resp).await.unwrap();
            assert!(resp.starts_with("HTTP/1.1 416 Range Not Satisfiable"));
        }

        let _ = srv.await;
        let _ = std::fs::remove_file(&tmp_file);
    }
}
