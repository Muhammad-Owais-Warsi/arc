use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use gpui_kit::{Image, ImageFormat};
use serde_json::{Value, json};
use url::Url;

const EMBED_LIMIT: u64 = 256 * 1024;
const IMAGE_LIMIT: usize = 4 * 1024 * 1024;
const IMAGE_SIDE: u32 = 2000;
pub const IMAGE_EXTENSIONS: [&str; 8] =
    ["png", "jpg", "jpeg", "webp", "gif", "bmp", "tif", "tiff"];

#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    Request(String),
    Collection(String),
    File(PathBuf),
    Folder(PathBuf),
    Picture(Arc<Image>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Attachment {
    pub source: Source,
    pub name: String,
    pub location: String,
}

impl Attachment {
    pub fn saved(path: &str, is_request: bool) -> Self {
        let name = path.rsplit('/').next().unwrap_or(path).to_string();
        let source = if is_request {
            Source::Request(path.to_string())
        } else {
            Source::Collection(path.to_string())
        };
        Self {
            source,
            name,
            location: path.to_string(),
        }
    }

    pub fn from_path(path: &Path) -> Result<Self, String> {
        let name = file_name(path);
        let details = std::fs::metadata(path).map_err(|err| format!("{name}: {err}"))?;
        let source = if details.is_dir() {
            Source::Folder(path.to_path_buf())
        } else if let Some(format) = image_format(path) {
            let bytes = std::fs::read(path).map_err(|err| format!("{name}: {err}"))?;
            let picture = fitted(Image::from_bytes(format, bytes))
                .map_err(|reason| format!("{name}: {reason}"))?;
            Source::Picture(Arc::new(picture))
        } else {
            Source::File(path.to_path_buf())
        };
        Ok(Self {
            source,
            name,
            location: path.to_string_lossy().into_owned(),
        })
    }

    pub fn from_image(image: Image) -> Result<Self, String> {
        Ok(Self {
            source: Source::Picture(Arc::new(fitted(image)?)),
            name: "Image".into(),
            location: "Pasted image".into(),
        })
    }

    pub fn from_encoded(mime: &str, data: &str) -> Option<Self> {
        let format = ImageFormat::from_mime_type(mime)?;
        let bytes = STANDARD.decode(data).ok()?;
        Self::from_image(Image::from_bytes(format, bytes)).ok()
    }

    pub fn mention(&self) -> String {
        match &self.source {
            Source::Request(path) | Source::Collection(path) => format!("@{path}"),
            _ => format!("@{}", self.name),
        }
    }

    pub fn picture(&self) -> Option<&Arc<Image>> {
        match &self.source {
            Source::Picture(picture) => Some(picture),
            _ => None,
        }
    }

    pub fn block(&self, mask: &impl Fn(&str) -> String) -> Result<Option<Value>, String> {
        match &self.source {
            Source::Request(_) | Source::Collection(_) => Ok(None),
            Source::Picture(picture) => Ok(Some(json!({
                "type": "image",
                "mimeType": picture.format.mime_type(),
                "data": STANDARD.encode(&picture.bytes),
            }))),
            Source::Folder(path) => self.link(path).map(Some),
            Source::File(path) => match self.embedded_text(path)? {
                Some(text) => Ok(Some(json!({
                    "type": "resource",
                    "resource": {
                        "uri": file_url(path)?,
                        "mimeType": "text/plain",
                        "text": mask(&text),
                    },
                }))),
                None => self.link(path).map(Some),
            },
        }
    }

    fn embedded_text(&self, path: &Path) -> Result<Option<String>, String> {
        let describe = |err: std::io::Error| format!("{} could not be read: {err}", self.name);
        if std::fs::metadata(path).map_err(describe)?.len() > EMBED_LIMIT {
            return Ok(None);
        }
        let bytes = std::fs::read(path).map_err(describe)?;
        Ok(String::from_utf8(bytes).ok())
    }

    fn link(&self, path: &Path) -> Result<Value, String> {
        Ok(json!({"type": "resource_link", "name": self.name, "uri": file_url(path)?}))
    }
}

fn file_name(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    name.to_string_lossy()
        .chars()
        .filter(|letter| !letter.is_control())
        .collect()
}

fn file_url(path: &Path) -> Result<String, String> {
    Url::from_file_path(path)
        .map(String::from)
        .map_err(|()| format!("{} is not a full path", path.display()))
}

fn image_format(path: &Path) -> Option<ImageFormat> {
    let extension = path.extension()?.to_str()?.to_lowercase();
    match extension.as_str() {
        "png" => Some(ImageFormat::Png),
        "jpg" | "jpeg" => Some(ImageFormat::Jpeg),
        "webp" => Some(ImageFormat::Webp),
        "gif" => Some(ImageFormat::Gif),
        "bmp" => Some(ImageFormat::Bmp),
        "tif" | "tiff" => Some(ImageFormat::Tiff),
        _ => None,
    }
}

fn fitted(original: Image) -> Result<Image, String> {
    let accepted = matches!(
        original.format,
        ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::Webp | ImageFormat::Gif
    );
    if accepted && original.bytes.len() <= IMAGE_LIMIT {
        return Ok(original);
    }
    let decoded = image::load_from_memory(&original.bytes)
        .map_err(|_| "This kind of image cannot be attached".to_string())?;
    let decoded = if decoded.width().max(decoded.height()) > IMAGE_SIDE {
        decoded.thumbnail(IMAGE_SIDE, IMAGE_SIDE)
    } else {
        decoded
    };
    let mut bytes = Vec::new();
    decoded
        .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
        .map_err(|err| err.to_string())?;
    if bytes.len() > IMAGE_LIMIT {
        return Err("This image is too large to attach".into());
    }
    Ok(Image::from_bytes(ImageFormat::Png, bytes))
}
