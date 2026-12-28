use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    TimedOut,
    Unreachable,
    Cancelled,
    Failed,
}

impl Failure {
    pub fn of(err: &anyhow::Error) -> Failure {
        let Some(reqwest) = err.chain().find_map(|cause| cause.downcast_ref::<reqwest::Error>()) else {
            return Failure::Failed;
        };
        if reqwest.is_timeout() {
            Failure::TimedOut
        } else if reqwest.is_connect() {
            Failure::Unreachable
        } else {
            Failure::Failed
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Failure::TimedOut => "Timed out",
            Failure::Unreachable => "Couldn't connect",
            Failure::Cancelled => "Cancelled",
            Failure::Failed => "Failed",
        }
    }

    pub fn message(self, err: Option<&anyhow::Error>, timeout: Option<Duration>) -> String {
        let reason = err.map(root_cause).unwrap_or_default();
        match self {
            Failure::TimedOut => match timeout {
                Some(limit) => format!(
                    "The request timed out after {}. Change the timeout in this request's Settings tab.",
                    elapsed(limit)
                ),
                None => "The request timed out.".into(),
            },
            Failure::Unreachable => {
                format!("Arc couldn't connect to the server. Check the address, and that the server is running.\n\n{reason}")
            }
            Failure::Cancelled => "The request was cancelled.".into(),
            Failure::Failed => format!("The request failed.\n\n{reason}"),
        }
    }
}

pub fn elapsed(duration: Duration) -> String {
    let ms = duration.as_secs_f64() * 1000.;
    if ms < 10. {
        format!("{ms:.1} ms")
    } else if ms < 1000. {
        format!("{ms:.0} ms")
    } else if ms < 60_000. {
        format!("{:.2} s", ms / 1000.).replace(".00 s", " s")
    } else {
        let seconds = duration.as_secs();
        format!("{} min {} s", seconds / 60, seconds % 60)
    }
}

fn root_cause(err: &anyhow::Error) -> String {
    let causes: Vec<String> = err.chain().map(ToString::to_string).collect();
    let mut kept: Vec<&str> = Vec::new();
    for cause in &causes {
        if !kept.iter().any(|earlier| earlier.contains(cause.as_str())) {
            kept.push(cause);
        }
    }
    kept.join(": ")
}
