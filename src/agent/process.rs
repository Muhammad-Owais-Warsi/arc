use std::collections::VecDeque;
use std::path::Path;
use std::process::{Output, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};
use tokio::runtime::Handle;

use super::launch::{Launch, search_path};

const KEPT_LOG_LINES: usize = 12;
const ANSWER_LIMIT: Duration = Duration::from_secs(30);

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub struct AgentProcess {
    #[cfg(windows)]
    _tree: Option<super::process_tree::ProcessTree>,
    _child: Child,
    log: Arc<Mutex<VecDeque<String>>>,
}

impl AgentProcess {
    pub fn spawn(
        runtime: &Handle,
        launch: &Launch,
        folder: &Path,
    ) -> Result<(Self, ChildStdout, ChildStdin), String> {
        let _guard = runtime.enter();
        let mut command = command(launch);
        command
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
        launch: Launch,
        thread: String,
    ) -> Result<(), String> {
        let mut command = command(&launch);
        command
            .arg(thread)
            .env("NO_COLOR", "1")
            .stdin(Stdio::null())
            .kill_on_drop(true);
        let finished = finish(runtime, command).await?;
        if finished.status.success() {
            Ok(())
        } else {
            let reason = String::from_utf8_lossy(&finished.stderr).trim().to_string();
            Err(reason)
        }
    }

    pub async fn read(runtime: &Handle, launch: Launch) -> Option<String> {
        let mut command = command(&launch);
        command.stdin(Stdio::null()).kill_on_drop(true);
        let finished = finish(runtime, command).await.ok()?;
        finished
            .status
            .success()
            .then(|| String::from_utf8_lossy(&finished.stdout).into_owned())
    }

    pub fn recent_log(&self) -> String {
        let log = self.log.lock().unwrap_or_else(|err| err.into_inner());
        log.iter().cloned().collect::<Vec<_>>().join("\n")
    }
}

async fn finish(runtime: &Handle, mut command: Command) -> Result<Output, String> {
    runtime
        .spawn(async move { tokio::time::timeout(ANSWER_LIMIT, command.output()).await })
        .await
        .map_err(|err| err.to_string())?
        .map_err(|_| "The agent did not answer in time".to_string())?
        .map_err(|err| err.to_string())
}

fn command(launch: &Launch) -> Command {
    let mut command = Command::new(&launch.program);
    command
        .args(&launch.args)
        .env("PATH", search_path())
        .envs(&launch.env);
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);
    command
}
