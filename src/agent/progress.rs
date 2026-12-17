const MEGABYTE: f64 = 1_000_000.;
const EXACT_BELOW: f64 = 10.;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Stage {
    #[default]
    Starting,
    Downloading {
        received: u64,
        total: Option<u64>,
    },
    Unpacking,
    Stopping,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Installing {
    pub version: String,
    pub stage: Stage,
}

impl Stage {
    pub fn percent(self) -> Option<f32> {
        match self {
            Self::Downloading {
                received,
                total: Some(total),
            } if total > 0 => Some((received as f64 / total as f64 * 100.).min(100.) as f32),
            _ => None,
        }
    }

    pub fn text(self) -> String {
        match self {
            Self::Starting => "Starting the download…".into(),
            Self::Downloading {
                received,
                total: Some(total),
            } if received >= total => "Finishing…".into(),
            Self::Downloading {
                received,
                total: Some(total),
            } => format!("{} of {} MB", megabytes(received), megabytes(total)),
            Self::Downloading { received, .. } => {
                format!("{} MB downloaded so far", megabytes(received))
            }
            Self::Unpacking => "Unpacking…".into(),
            Self::Stopping => "Stopping…".into(),
        }
    }
}

fn megabytes(bytes: u64) -> String {
    match bytes as f64 / MEGABYTE {
        size if size < EXACT_BELOW => format!("{size:.1}"),
        size => format!("{size:.0}"),
    }
}
