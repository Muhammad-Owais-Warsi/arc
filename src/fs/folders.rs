use std::path::PathBuf;

const NAME: &str = if cfg!(debug_assertions) {
    "arc"
} else {
    "arc-api-client"
};

pub fn config_dir() -> PathBuf {
    separate_home("config").unwrap_or_else(|| {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join(format!(".{NAME}"))
    })
}

pub fn local_dir() -> PathBuf {
    separate_home("local").unwrap_or_else(|| {
        dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join(NAME)
    })
}

fn separate_home(part: &str) -> Option<PathBuf> {
    if !cfg!(debug_assertions) {
        return None;
    }
    std::env::var_os("ARC_HOME").map(|home| PathBuf::from(home).join(part))
}
