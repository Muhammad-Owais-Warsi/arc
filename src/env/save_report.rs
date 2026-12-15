use std::io;
use std::path::PathBuf;

use gpui_kit::App;

use crate::toast::{ToastRoot, ToastVariant};

pub fn saved(result: io::Result<Option<PathBuf>>, cx: &mut App) -> bool {
    match result {
        Ok(None) => true,
        Ok(Some(kept)) => {
            let name = kept.file_name().unwrap_or_default().to_string_lossy();
            ToastRoot::show_detail(
                cx,
                ToastVariant::Error,
                "The environments file was damaged".into(),
                format!("Saved a fresh one. The old file is kept as .arc/{name}").into(),
            );
            true
        }
        Err(err) => {
            ToastRoot::show_detail(
                cx,
                ToastVariant::Error,
                "Could not save environments".into(),
                err.to_string().into(),
            );
            false
        }
    }
}
