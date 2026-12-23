pub struct Gpu {
    pub device: String,
    pub driver: String,
    pub driver_info: String,
}

pub struct Specs {
    pub version: String,
    pub commit: Option<String>,
    pub build: &'static str,
    pub os: String,
    pub memory: Option<u64>,
    pub architecture: String,
    pub gpu: Option<Gpu>,
}

const GIB: f64 = 1024.0 * 1024.0 * 1024.0;

pub fn memory(bytes: u64) -> String {
    format!("{:.1} GiB", bytes as f64 / GIB)
}

pub fn short_commit(sha: &str) -> Option<String> {
    let sha = sha.trim();
    (!sha.is_empty()).then(|| sha.chars().take(7).collect())
}

pub fn text(specs: &Specs) -> String {
    let build = match &specs.commit {
        Some(commit) => format!("{}, {commit}", specs.build),
        None => specs.build.to_string(),
    };
    let mut lines = vec![
        format!("Arc: v{} ({build})", specs.version),
        format!("OS: {}", specs.os),
        format!(
            "Memory: {}",
            specs.memory.map(memory).unwrap_or_else(|| "unknown".to_string())
        ),
        format!("Architecture: {}", specs.architecture),
    ];
    if let Some(gpu) = &specs.gpu {
        let parts: Vec<&str> = [gpu.device.as_str(), gpu.driver.as_str(), gpu.driver_info.as_str()]
            .into_iter()
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .collect();
        if !parts.is_empty() {
            lines.push(format!("GPU: {}", parts.join(" || ")));
        }
    }
    lines.join("\n")
}
