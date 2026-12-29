use reqwest::StatusCode;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Outcome {
    Answered(u16),
    TimedOut,
    CouldNotConnect,
    ConnectionLost,
    NotSent,
}

impl Outcome {
    pub fn is_success(self) -> bool {
        matches!(self, Self::Answered(status) if status < 400)
    }

    pub fn label(self) -> String {
        match self {
            Self::Answered(status) => {
                let reason = StatusCode::from_u16(status)
                    .ok()
                    .and_then(|status| status.canonical_reason())
                    .unwrap_or_default();
                format!("{status} {reason}").trim().to_string()
            }
            Self::TimedOut => "Timed out".into(),
            Self::CouldNotConnect => "Could not connect".into(),
            Self::ConnectionLost => "Connection lost".into(),
            Self::NotSent => "Could not be sent".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sample {
    pub number: usize,
    pub sent_at: f64,
    pub outcome: Outcome,
    pub wait_ms: f64,
    pub download_ms: f64,
    pub size: usize,
    pub detail: String,
}

impl Sample {
    pub fn total_ms(&self) -> f64 {
        self.wait_ms + self.download_ms
    }

    pub fn response_time(&self) -> Option<f64> {
        matches!(self.outcome, Outcome::Answered(_) | Outcome::TimedOut).then(|| self.total_ms())
    }
}
