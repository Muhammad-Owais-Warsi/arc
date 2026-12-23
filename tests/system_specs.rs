#[path = "../src/system_specs/text.rs"]
mod text;
#[path = "../src/system_specs/linux.rs"]
mod linux;

use linux::{meminfo_total, os_release_name};
use text::{Gpu, Specs, memory, short_commit};

fn specs() -> Specs {
    Specs {
        version: "0.1.0".to_string(),
        commit: Some("3b41dc2".to_string()),
        build: "release",
        os: "Windows 10.0.26300".to_string(),
        memory: Some(16_428_822_528),
        architecture: "x86_64".to_string(),
        gpu: Some(Gpu {
            device: "AMD Radeon(TM) Graphics".to_string(),
            driver: "AMD Corporation".to_string(),
            driver_info: "32.0.21045.35002".to_string(),
        }),
    }
}

#[test]
fn the_report_lists_every_line_in_order() {
    assert_eq!(
        text::text(&specs()),
        "Arc: v0.1.0 (release, 3b41dc2)\n\
         OS: Windows 10.0.26300\n\
         Memory: 15.3 GiB\n\
         Architecture: x86_64\n\
         GPU: AMD Radeon(TM) Graphics || AMD Corporation || 32.0.21045.35002"
    );
}

#[test]
fn missing_details_are_left_out_or_marked_unknown() {
    let mut bare = specs();
    bare.commit = None;
    bare.build = "dev";
    bare.memory = None;
    bare.gpu = Some(Gpu {
        device: "llvmpipe".to_string(),
        driver: String::new(),
        driver_info: " ".to_string(),
    });
    let report = text::text(&bare);
    assert!(report.starts_with("Arc: v0.1.0 (dev)\n"));
    assert!(report.contains("Memory: unknown"));
    assert!(report.ends_with("GPU: llvmpipe"));
    bare.gpu = None;
    assert!(!text::text(&bare).contains("GPU"));
}

#[test]
fn memory_reads_in_gibibytes() {
    assert_eq!(memory(8 * 1024 * 1024 * 1024), "8.0 GiB");
    assert_eq!(memory(16_428_822_528), "15.3 GiB");
}

#[test]
fn commits_are_shortened_to_seven_characters() {
    assert_eq!(short_commit("3b41dc26161f439597e42a189131").as_deref(), Some("3b41dc2"));
    assert_eq!(short_commit("  "), None);
}

#[test]
fn linux_names_come_from_os_release() {
    let text = "NAME=\"Ubuntu\"\nPRETTY_NAME=\"Ubuntu 24.04.1 LTS\"\nID=ubuntu\n";
    assert_eq!(os_release_name(text).as_deref(), Some("Ubuntu 24.04.1 LTS"));
    assert_eq!(os_release_name("NAME=Arch Linux\n").as_deref(), Some("Arch Linux"));
    assert_eq!(os_release_name("ID=x\n"), None);
}

#[test]
fn linux_memory_comes_from_meminfo() {
    let text = "MemTotal:       16043772 kB\nMemFree:         1234 kB\n";
    assert_eq!(meminfo_total(text), Some(16_043_772 * 1024));
    assert_eq!(meminfo_total("MemFree: 1 kB\n"), None);
}
