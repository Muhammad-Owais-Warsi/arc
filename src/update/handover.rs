use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};

const CHECK_RUN: &str = "--arc-check";
const READY_FILE: &str = "--arc-ready-file";

pub enum Progress {
    Starting,
    Ready,
    Exited,
}

pub struct Handover {
    child: Child,
    ready: PathBuf,
}

impl Handover {
    pub fn start(program: &Path) -> io::Result<Self> {
        let ready = std::env::temp_dir().join(format!("arc-ready-{}", std::process::id()));
        let _ = std::fs::remove_file(&ready);
        let child = Command::new(program).arg(READY_FILE).arg(&ready).spawn()?;
        Ok(Self { child, ready })
    }

    pub fn progress(&mut self) -> Progress {
        if self.ready.exists() {
            let _ = std::fs::remove_file(&self.ready);
            return Progress::Ready;
        }
        match self.child.try_wait() {
            Ok(None) => Progress::Starting,
            _ => Progress::Exited,
        }
    }
}

pub fn is_check_run() -> bool {
    std::env::args_os().skip(1).any(|arg| arg == CHECK_RUN)
}

pub fn check_run(program: &Path) -> bool {
    let mut command = Command::new(program);
    command.arg(CHECK_RUN);
    hide_console(&mut command);
    command.status().is_ok_and(|status| status.success())
}

pub fn announce_ready() {
    if let Some(ready) = ready_file(std::env::args_os()) {
        let _ = std::fs::write(ready, "");
    }
}

pub fn ready_file(args: impl IntoIterator<Item = OsString>) -> Option<PathBuf> {
    let mut args = args.into_iter().skip(1);
    args.find(|arg| arg == READY_FILE)?;
    args.next().map(PathBuf::from)
}

#[cfg(windows)]
fn hide_console(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn hide_console(_: &mut Command) {}
