use std::collections::VecDeque;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};
use tokio::runtime::Handle;

use super::catalog::AgentCommand;

const KEPT_LOG_LINES: usize = 12;
const DELETE_LIMIT: Duration = Duration::from_secs(30);

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[cfg(windows)]
const EXTENSIONS: &[&str] = &["exe", "cmd", "bat"];
#[cfg(not(windows))]
const EXTENSIONS: &[&str] = &[""];

pub struct AgentProcess {
    #[cfg(windows)]
    _tree: Option<super::process_tree::ProcessTree>,
    _child: Child,
    log: Arc<Mutex<VecDeque<String>>>,
}

impl AgentProcess {
    pub fn spawn(
        runtime: &Handle,
        agent: &AgentCommand,
        folder: &Path,
    ) -> Result<(Self, ChildStdout, ChildStdin), String> {
        let _guard = runtime.enter();
        let mut command = command(agent)?;
        command
            .args(agent.args)
            .envs(agent.env.iter().copied())
            .current_dir(folder)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        let mut child = command.spawn().map_err(|err| err.to_string())?;
        #[cfg(windows)]
        let tree = child
            .raw_handle()
            .and_then(|handle| super::process_tree::ProcessTree::owning(handle).ok());
        let (Some(stdout), Some(stdin), Some(stderr)) =
            (child.stdout.take(), child.stdin.take(), child.stderr.take())
        else {
            return Err("The agent started without its pipes".into());
        };
        let log = Arc::<Mutex<VecDeque<String>>>::default();
        let kept = log.clone();
        runtime.spawn(async move {
            let mut lines = BufReader::new(stderr).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let mut kept = kept.lock().unwrap_or_else(|err| err.into_inner());
                if kept.len() == KEPT_LOG_LINES {
                    kept.pop_front();
                }
                kept.push_back(line);
            }
        });
        let process = Self {
            #[cfg(windows)]
            _tree: tree,
            _child: child,
            log,
        };
        Ok((process, stdout, stdin))
    }

    pub async fn delete_thread(
        runtime: &Handle,
        agent: &'static AgentCommand,
        thread: String,
    ) -> Result<(), String> {
        let mut command = command(agent)?;
        command
            .args(agent.delete_thread)
            .arg(thread)
            .env("NO_COLOR", "1")
            .stdin(Stdio::null())
            .kill_on_drop(true);
        let finished = runtime
            .spawn(async move { tokio::time::timeout(DELETE_LIMIT, command.output()).await })
            .await
            .map_err(|err| err.to_string())?
            .map_err(|_| format!("{} did not answer in time", agent.name))?
            .map_err(|err| err.to_string())?;
        if finished.status.success() {
            Ok(())
        } else {
            let reason = String::from_utf8_lossy(&finished.stderr).trim().to_string();
            Err(reason)
        }
    }

    pub fn recent_log(&self) -> String {
        let log = self.log.lock().unwrap_or_else(|err| err.into_inner());
        log.iter().cloned().collect::<Vec<_>>().join("\n")
    }
}

fn command(agent: &AgentCommand) -> Result<Command, String> {
    let program = find_program(agent.program, std::env::var_os("PATH").as_deref())
        .ok_or_else(|| format!("{} is not installed or not on your PATH", agent.program))?;
    let mut command = Command::new(program);
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);
    Ok(command)
}

pub fn find_program(name: &str, search: Option<&OsStr>) -> Option<PathBuf> {
    std::env::split_paths(search?)
        .flat_map(|folder| {
            EXTENSIONS
                .iter()
                .map(move |extension| folder.join(name).with_extension(extension))
        })
        .find(|candidate| candidate.is_file())
}
