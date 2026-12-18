use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ring::rand::SystemRandom;
use ring::signature::{ED25519, Ed25519KeyPair, KeyPair, UnparsedPublicKey};

const USAGE: &str = "arc-sign keygen <private key> <public key>
arc-sign sign <private key> <file>
arc-sign verify <public key> <file>";

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let outcome = match words.as_slice() {
        ["keygen", private, public] => keygen(Path::new(private), Path::new(public)),
        ["sign", private, file] => sign(Path::new(private), Path::new(file)),
        ["verify", public, file] => verify(Path::new(public), Path::new(file)),
        _ => Err(USAGE.into()),
    };
    match outcome {
        Ok(said) => {
            println!("{said}");
            ExitCode::SUCCESS
        }
        Err(problem) => {
            eprintln!("{problem}");
            ExitCode::FAILURE
        }
    }
}

fn keygen(private: &Path, public: &Path) -> Result<String, String> {
    if private.exists() {
        return Err(format!("{} already exists. Arc's key is never replaced by accident.", private.display()));
    }
    let document = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).map_err(|_| "Couldn't make a key")?;
    let pair = Ed25519KeyPair::from_pkcs8(document.as_ref()).map_err(|_| "Couldn't read the new key")?;
    write(private, &STANDARD.encode(document.as_ref()))?;
    write(public, &STANDARD.encode(pair.public_key().as_ref()))?;
    Ok(format!("Made the signing key at {}. Keep a copy somewhere safe and never share it.", private.display()))
}

fn sign(private: &Path, file: &Path) -> Result<String, String> {
    let document = STANDARD.decode(read(private)?.trim()).map_err(|_| "The signing key is damaged")?;
    let pair = Ed25519KeyPair::from_pkcs8(&document).map_err(|_| "The signing key is damaged")?;
    let signature = pair.sign(&fs::read(file).map_err(|err| format!("{}: {err}", file.display()))?);
    let target = signature_path(file);
    write(&target, &STANDARD.encode(signature.as_ref()))?;
    Ok(format!("Signed {}", file.display()))
}

fn verify(public: &Path, file: &Path) -> Result<String, String> {
    let key = STANDARD.decode(read(public)?.trim()).map_err(|_| "The public key is damaged")?;
    let signature = STANDARD.decode(read(&signature_path(file))?.trim()).map_err(|_| "The signature is damaged")?;
    let text = fs::read(file).map_err(|err| format!("{}: {err}", file.display()))?;
    UnparsedPublicKey::new(&ED25519, key)
        .verify(&text, &signature)
        .map_err(|_| format!("{} doesn't match its signature", file.display()))?;
    Ok(format!("{} is signed by this key", file.display()))
}

fn signature_path(file: &Path) -> PathBuf {
    let mut name = file.as_os_str().to_owned();
    name.push(".sig");
    PathBuf::from(name)
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|err| format!("{}: {err}", path.display()))
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    fs::write(path, format!("{text}\n")).map_err(|err| format!("{}: {err}", path.display()))
}
