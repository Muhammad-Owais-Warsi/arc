use std::path::PathBuf;

const NAME: &str = if cfg!(debug_assertions) {
    "arc"
} else {
    "arc-api-client"
};

pub fn config_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(format!(".{NAME}"))
}

pub fn local_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(NAME)
}
