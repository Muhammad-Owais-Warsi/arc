use std::path::Path;

use tokio::process::Command;
use tokio::task::AbortHandle;

use super::launch::{Launch, find_program, search_path};
use crate::http::HttpClient;

pub const CAN_OPEN: bool = cfg!(windows);

#[cfg(windows)]
const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;

struct ClosesWindow(AbortHandle);

impl Drop for ClosesWindow {
    fn drop(&mut self) {
        self.0.abort();
    }
}

pub async fn run_until_dropped(launch: Launch) -> Result<(), String> {
    let running = HttpClient::runtime().spawn(run(launch));
    let _window = ClosesWindow(running.abort_handle());
    running.await.unwrap_or_else(|err| Err(err.to_string()))
}

async fn run(launch: Launch) -> Result<(), String> {
    let search = search_path();
    let name = launch.program.to_string_lossy();
    let program = find_program(&name, &search).ok_or_else(|| format!("Could not find {name}"))?;
    let mut window = console(&program)
        .args(&launch.args)
        .envs(&launch.env)
        .env("PATH", &search)
        .kill_on_drop(true)
        .spawn()
        .map_err(|err| err.to_string())?;
    #[cfg(windows)]
    let _tree = window
        .raw_handle()
        .and_then(|handle| super::process_tree::ProcessTree::owning(handle).ok());
    let status = window.wait().await.map_err(|err| err.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err("The window closed before it finished".into())
    }
}

#[cfg(windows)]
fn console(program: &Path) -> Command {
    let mut command = Command::new(program);
    command.creation_flags(CREATE_NEW_CONSOLE);
    command
}

#[cfg(not(windows))]
fn console(program: &Path) -> Command {
    Command::new(program)
}
