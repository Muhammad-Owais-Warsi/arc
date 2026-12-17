use std::io::Read;
use std::path::Path;

use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

const PIECE: usize = 64 * 1024;

pub async fn download(
    client: &reqwest::Client,
    link: &str,
    target: &Path,
    checksum: Option<&str>,
    progress: impl Fn(u64, Option<u64>),
) -> Result<(), String> {
    let failed = |err: reqwest::Error| format!("Could not download it: {err}");
    let mut response = client
        .get(link)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(failed)?;
    let mut file = tokio::fs::File::create(target)
        .await
        .map_err(|err| err.to_string())?;
    let total = response.content_length();
    let mut received = 0;
    let mut digest = Sha256::new();
    while let Some(piece) = response.chunk().await.map_err(failed)? {
        digest.update(&piece);
        file.write_all(&piece).await.map_err(|err| err.to_string())?;
        received += piece.len() as u64;
        progress(received, total);
    }
    file.flush().await.map_err(|err| err.to_string())?;
    match checksum {
        Some(expected) if !is_same(expected, digest) => {
            Err("The download doesn't match what was published, so it wasn't installed".into())
        }
        _ => Ok(()),
    }
}

pub fn matches_checksum(file: &Path, expected: &str) -> bool {
    let Ok(mut file) = std::fs::File::open(file) else {
        return false;
    };
    let mut digest = Sha256::new();
    let mut piece = vec![0; PIECE];
    loop {
        match file.read(&mut piece) {
            Ok(0) => return is_same(expected, digest),
            Ok(read) => digest.update(&piece[..read]),
            Err(_) => return false,
        }
    }
}

fn is_same(expected: &str, digest: Sha256) -> bool {
    expected.eq_ignore_ascii_case(&format!("{:x}", digest.finalize()))
}
