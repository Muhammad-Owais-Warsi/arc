#[derive(Clone)]
pub struct ResponseHeaders {
    pub headers: Vec<(String, String)>,
    pub response_size: usize,
}

#[derive(Clone)]
pub struct ResponseBody {
    pub body: String,
    pub response_size: usize,
    pub content_type: String,
    pub raw: Option<std::sync::Arc<Vec<u8>>>,
}

pub const MAX_RAW_BYTES: usize = 16 * 1024 * 1024;

const SIGNATURES: [(&[u8], &str); 9] = [
    (b"\x89PNG\r\n\x1a\n", "image/png"),
    (b"\xff\xd8\xff", "image/jpeg"),
    (b"GIF87a", "image/gif"),
    (b"GIF89a", "image/gif"),
    (b"%PDF-", "application/pdf"),
    (b"PK\x03\x04", "application/zip"),
    (b"\x1f\x8b", "application/gzip"),
    (b"OggS", "audio/ogg"),
    (b"\x7fELF", "application/x-executable"),
];

pub fn sniff(bytes: &[u8]) -> Option<&'static str> {
    if bytes.len() >= 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP" {
        return Some("image/webp");
    }
    if is_bitmap(bytes) {
        return Some("image/bmp");
    }
    SIGNATURES
        .iter()
        .find(|(signature, _)| bytes.starts_with(signature))
        .map(|(_, media_type)| *media_type)
}

fn is_bitmap(bytes: &[u8]) -> bool {
    bytes.len() >= 6
        && bytes.starts_with(b"BM")
        && u32::from_le_bytes([bytes[2], bytes[3], bytes[4], bytes[5]]) as usize == bytes.len()
}

pub fn effective_type(content_type: &str, bytes: &[u8]) -> String {
    sniff(bytes)
        .map(|sniffed| sniffed.to_string())
        .unwrap_or_else(|| content_type.to_string())
}

pub fn describe(content_type: &str) -> &'static str {
    match content_type.split(';').next().unwrap_or("").trim() {
        "application/pdf" => "PDF document",
        "application/zip" => "ZIP archive",
        "application/gzip" => "gzip archive",
        "application/x-executable" => "Executable",
        "audio/ogg" => "Ogg audio",
        "application/octet-stream" => "Binary data",
        other if other.starts_with("image/") => "Image",
        other if other.starts_with("audio/") => "Audio",
        other if other.starts_with("video/") => "Video",
        other if other.starts_with("font/") => "Font",
        _ => "Binary data",
    }
}

pub fn extension_for(content_type: &str) -> &'static str {
    match content_type.split(';').next().unwrap_or("").trim() {
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "image/gif" => "gif",
        "image/webp" => "webp",
        "image/bmp" => "bmp",
        "image/svg+xml" => "svg",
        "application/pdf" => "pdf",
        "application/zip" => "zip",
        "application/gzip" => "gz",
        "audio/ogg" => "ogg",
        _ => "bin",
    }
}

pub fn hex_dump(bytes: &[u8], limit: usize) -> String {
    let shown = bytes.len().min(limit);
    let mut out = String::with_capacity(shown / 16 * 78 + 64);
    for (row, chunk) in bytes[..shown].chunks(16).enumerate() {
        out.push_str(&format!("{:08x}  ", row * 16));
        for (ix, byte) in chunk.iter().enumerate() {
            out.push_str(&format!("{byte:02x} "));
            if ix == 7 {
                out.push(' ');
            }
        }
        for ix in chunk.len()..16 {
            out.push_str("   ");
            if ix == 7 {
                out.push(' ');
            }
        }
        out.push_str(" |");
        for byte in chunk {
            out.push(if byte.is_ascii_graphic() || *byte == b' ' {
                *byte as char
            } else {
                '.'
            });
        }
        out.push_str("|\n");
    }
    if bytes.len() > shown {
        out.push_str(&format!("\n… {} more bytes\n", bytes.len() - shown));
    }
    out
}

pub fn highlighter_for(content_type: &str) -> &'static str {
    let essence = content_type
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    match essence.as_str() {
        "text/html" | "application/xhtml+xml" => "html",
        "text/markdown" => "markdown",
        "text/css" => "css",
        "text/yaml" | "application/yaml" | "application/x-yaml" => "yaml",
        "application/toml" | "text/toml" => "toml",
        "text/javascript" | "application/javascript" => "javascript",
        other if other.ends_with("+json") || other == "application/json" => "json",
        other if other.ends_with("+xml") || other == "application/xml" || other == "text/xml" => {
            "html"
        }
        other if other.starts_with("text/") => "text",
        "" => "json",
        _ => "text",
    }
}

pub fn is_textual(content_type: &str) -> bool {
    let essence = content_type
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if essence.is_empty() {
        return true;
    }
    if essence.starts_with("image/") {
        return false;
    }
    essence.starts_with("text/")
        || essence.ends_with("+json")
        || essence.ends_with("+xml")
        || matches!(
            essence.as_str(),
            "application/json"
                | "application/xml"
                | "application/javascript"
                | "application/yaml"
                | "application/x-yaml"
                | "application/toml"
                | "application/graphql"
                | "application/x-ndjson"
                | "application/x-www-form-urlencoded"
        )
}

pub fn is_image(content_type: &str) -> bool {
    content_type.trim().to_ascii_lowercase().starts_with("image/")
}

#[derive(Clone)]
pub struct RequestStats {
    pub header_size: usize,
    pub body_size: usize,
    pub size: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ResponseCookie {
    pub name: String,
    pub value: String,
    pub domain: Option<String>,
    pub path: Option<String>,
    pub expires: Option<std::time::SystemTime>,
    pub secure: bool,
    pub http_only: bool,
}

#[derive(Clone)]
pub struct Response {
    pub status_code: u16,
    pub status_text: String,
    pub headers: ResponseHeaders,
    pub body: ResponseBody,
    pub cookies: Vec<ResponseCookie>,
    pub request: RequestStats,
    pub response_size: usize,
    pub duration: std::time::Duration,
}
