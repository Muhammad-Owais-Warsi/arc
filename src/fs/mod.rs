use std::path::PathBuf;

pub mod atomic;
pub mod env;
pub mod env_tokens;
pub mod file_name;
pub mod first_run;
pub mod request;
pub mod settings;
pub mod var_suggest;
pub mod workspace;

pub fn local_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("arc")
}
