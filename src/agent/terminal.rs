use std::path::Path;

use tokio::process::Command;

use super::launch::{Launch, find_program, search_path};

pub const CAN_OPEN: bool = cfg!(windows);

#[cfg(windows)]
const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;

pub async fn run(launch: Launch) -> Result<(), String> {
    let search = search_path();
    let name = launch.program.to_string_lossy();
    let program = find_program(&name, &search).ok_or_else(|| format!("Could not find {name}"))?;
    let status = console(&program)
        .args(&launch.args)
        .envs(&launch.env)
        .env("PATH", &search)
        .status()
        .await
        .map_err(|err| err.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err("The login window closed before it finished".into())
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
