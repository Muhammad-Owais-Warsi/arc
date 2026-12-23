use gpui_kit::Window;

use super::text::{Gpu, Specs, short_commit};
use crate::update::version::Version;

pub fn collect(window: &Window) -> Specs {
    Specs {
        version: Version::current().to_string(),
        commit: option_env!("GITHUB_SHA").and_then(short_commit),
        build: if cfg!(debug_assertions) { "dev" } else { "release" },
        os: os(),
        memory: memory(),
        architecture: std::env::consts::ARCH.to_string(),
        gpu: window.gpu_specs().map(|specs| Gpu {
            device: specs.device_name,
            driver: specs.driver_name,
            driver_info: specs.driver_info,
        }),
    }
}

#[cfg(windows)]
fn os() -> String {
    use windows_sys::Wdk::System::SystemServices::RtlGetVersion;
    use windows_sys::Win32::System::SystemInformation::OSVERSIONINFOW;
    let mut info: OSVERSIONINFOW = unsafe { std::mem::zeroed() };
    info.dwOSVersionInfoSize = std::mem::size_of::<OSVERSIONINFOW>() as u32;
    if unsafe { RtlGetVersion(&mut info) } == 0 {
        format!(
            "Windows {}.{}.{}",
            info.dwMajorVersion, info.dwMinorVersion, info.dwBuildNumber
        )
    } else {
        "Windows".to_string()
    }
}

#[cfg(windows)]
fn memory() -> Option<u64> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut status: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    status.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    (unsafe { GlobalMemoryStatusEx(&mut status) } != 0).then_some(status.ullTotalPhys)
}

#[cfg(target_os = "macos")]
fn os() -> String {
    match command_output("sw_vers", &["-productVersion"]) {
        Some(version) => format!("macOS {version}"),
        None => "macOS".to_string(),
    }
}

#[cfg(target_os = "macos")]
fn memory() -> Option<u64> {
    command_output("sysctl", &["-n", "hw.memsize"])?.parse().ok()
}

#[cfg(target_os = "macos")]
fn command_output(program: &str, args: &[&str]) -> Option<String> {
    let output = std::process::Command::new(program).args(args).output().ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    let text = text.trim();
    (output.status.success() && !text.is_empty()).then(|| text.to_string())
}

#[cfg(not(any(windows, target_os = "macos")))]
fn os() -> String {
    std::fs::read_to_string("/etc/os-release")
        .ok()
        .and_then(|text| super::linux::os_release_name(&text))
        .unwrap_or_else(|| std::env::consts::OS.to_string())
}

#[cfg(not(any(windows, target_os = "macos")))]
fn memory() -> Option<u64> {
    std::fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|text| super::linux::meminfo_total(&text))
}
