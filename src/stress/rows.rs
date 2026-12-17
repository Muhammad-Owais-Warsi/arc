use std::cmp::Ordering;

use super::sample::{Outcome, Sample};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Span {
    pub from: f64,
    pub to: Option<f64>,
}

impl Span {
    fn holds(&self, value: f64) -> bool {
        value >= self.from && self.to.is_none_or(|to| value < to)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Filter {
    pub sent: Option<Span>,
    pub time: Option<Span>,
    pub outcome: Option<Outcome>,
}

impl Filter {
    pub fn keeps(&self, sample: &Sample) -> bool {
        self.sent.is_none_or(|span| span.holds(sample.sent_at))
            && self.outcome.is_none_or(|outcome| outcome == sample.outcome)
            && self
                .time
                .is_none_or(|span| sample.response_time().is_some_and(|time| span.holds(time)))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Column {
    Number,
    Sent,
    Outcome,
    Wait,
    Download,
    Total,
    Size,
}

impl Column {
    pub const ALL: [Self; 7] = [
        Self::Number,
        Self::Sent,
        Self::Outcome,
        Self::Wait,
        Self::Download,
        Self::Total,
        Self::Size,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Number => "#",
            Self::Sent => "Sent at",
            Self::Outcome => "Result",
            Self::Wait => "Waiting",
            Self::Download => "Download",
            Self::Total => "Total",
            Self::Size => "Size",
        }
    }

    fn compare(self, a: &Sample, b: &Sample) -> Ordering {
        match self {
            Self::Number => a.number.cmp(&b.number),
            Self::Sent => a.sent_at.total_cmp(&b.sent_at),
            Self::Outcome => a.outcome.cmp(&b.outcome),
            Self::Wait => a.wait_ms.total_cmp(&b.wait_ms),
            Self::Download => a.download_ms.total_cmp(&b.download_ms),
            Self::Total => a.total_ms().total_cmp(&b.total_ms()),
            Self::Size => a.size.cmp(&b.size),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sort {
    pub column: Column,
    pub descending: bool,
}

impl Sort {
    pub const IN_ORDER: Self = Self {
        column: Column::Number,
        descending: false,
    };
    pub const SLOWEST: Self = Self {
        column: Column::Total,
        descending: true,
    };

    pub fn toggled(self, column: Column) -> Self {
        Self {
            column,
            descending: self.column == column && !self.descending,
        }
    }
}

pub fn rows(samples: &[Sample], filter: &Filter, sort: Sort) -> Vec<usize> {
    let mut rows: Vec<usize> = (0..samples.len())
        .filter(|ix| filter.keeps(&samples[*ix]))
        .collect();
    rows.sort_by(|a, b| {
        let (a, b) = (&samples[*a], &samples[*b]);
        let order = sort.column.compare(a, b);
        let order = if sort.descending {
            order.reverse()
        } else {
            order
        };
        order.then(a.number.cmp(&b.number))
    });
    rows
}
