use std::collections::BTreeMap;

use super::sample::{Outcome, Sample};

const BANDS: f64 = 18.;
const BAND_STEPS: &[f64] = &[1., 2., 5., 10.];
const AXIS_INTERVALS: f64 = 4.;
const AXIS_STEPS: &[f64] = &[1., 1.5, 2., 2.5, 3., 4., 5., 6., 8., 10.];
const SMALLEST_STEP: f64 = 0.1;
const KEPT_UP: f64 = 0.95;
const ENOUGH_TO_JUDGE: usize = 10;

pub const USUAL_RATE: usize = 5;
pub const USUAL_SECONDS: u64 = 10;
pub const HIGHEST_RATE: usize = 500;
pub const LONGEST_SECONDS: u64 = 30;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plan {
    pub rate: usize,
    pub seconds: u64,
}

impl Default for Plan {
    fn default() -> Self {
        Self {
            rate: USUAL_RATE,
            seconds: USUAL_SECONDS,
        }
    }
}

impl Plan {
    pub fn checked(rate: Option<usize>, seconds: Option<u64>) -> Result<Self, String> {
        let usual = Self::default();
        let plan = Self {
            rate: rate.unwrap_or(usual.rate),
            seconds: seconds.unwrap_or(usual.seconds),
        };
        if !(1..=HIGHEST_RATE).contains(&plan.rate) {
            return Err(format!(
                "requests_per_second must be between 1 and {HIGHEST_RATE}"
            ));
        }
        if !(1..=LONGEST_SECONDS).contains(&plan.seconds) {
            return Err(format!("seconds must be between 1 and {LONGEST_SECONDS}"));
        }
        Ok(plan)
    }

    pub fn total(&self) -> usize {
        self.rate.saturating_mul(self.seconds as usize)
    }

    pub fn moment_width(&self) -> f64 {
        match self.seconds {
            _ if self.rate < 4 => 1.,
            0..=5 => 0.25,
            6..=15 => 0.5,
            _ => 1.,
        }
    }

    pub fn moment_count(&self) -> usize {
        (self.seconds as f64 / self.moment_width()).ceil() as usize
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Summary {
    pub count: usize,
    pub failed: usize,
    pub waiting: usize,
    pub bytes: usize,
    pub rate: Option<f64>,
    pub times: Option<Times>,
}

impl Summary {
    pub fn failed_share(&self) -> f64 {
        share(self.failed, self.count)
    }

    pub fn fell_behind(&self, plan: &Plan) -> bool {
        self.count + self.waiting >= ENOUGH_TO_JUDGE
            && self
                .rate
                .is_some_and(|rate| rate < plan.rate as f64 * KEPT_UP)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Times {
    pub fastest: f64,
    pub average: f64,
    pub p50: f64,
    pub p95: f64,
    pub p99: f64,
    pub slowest: f64,
}

impl Times {
    fn of(sorted: &[f64]) -> Option<Self> {
        Some(Self {
            fastest: *sorted.first()?,
            average: sorted.iter().sum::<f64>() / sorted.len() as f64,
            p50: percentile(sorted, 0.50),
            p95: percentile(sorted, 0.95),
            p99: percentile(sorted, 0.99),
            slowest: *sorted.last()?,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Moment {
    pub from: f64,
    pub to: f64,
    pub sent: usize,
    pub failed: usize,
    pub times: Option<Times>,
}

impl Moment {
    pub fn per_second(&self, count: usize) -> f64 {
        count as f64 / (self.to - self.from)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Band {
    pub from: f64,
    pub to: Option<f64>,
    pub count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OutcomeGroup {
    pub outcome: Outcome,
    pub count: usize,
    pub first_at: f64,
    pub last_at: f64,
    pub example: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Report {
    pub summary: Summary,
    pub moments: Vec<Moment>,
    pub bands: Vec<Band>,
    pub outcomes: Vec<OutcomeGroup>,
    pub sorted_times: Vec<f64>,
}

impl Report {
    pub fn of(sends: &[f64], samples: &[Sample], plan: &Plan, elapsed: f64) -> Self {
        let sorted_times = sorted(samples.iter().filter_map(Sample::response_time));
        let times = Times::of(&sorted_times);
        Self {
            summary: Summary {
                count: samples.len(),
                failed: failures(samples.iter()),
                waiting: sends.len().saturating_sub(samples.len()),
                bytes: samples.iter().map(|sample| sample.size).sum(),
                rate: sending_rate(sends),
                times,
            },
            moments: moments(sends, samples, plan, elapsed),
            bands: times
                .map(|times| bands(&sorted_times, &times))
                .unwrap_or_default(),
            outcomes: outcomes(samples),
            sorted_times,
        }
    }

    pub fn slower_than(&self, time: f64) -> f64 {
        let faster = self.sorted_times.partition_point(|known| *known < time);
        share(faster, self.sorted_times.len())
    }
}

pub fn share(part: usize, whole: usize) -> f64 {
    match whole {
        0 => 0.,
        whole => part as f64 * 100. / whole as f64,
    }
}

pub fn percentile(sorted: &[f64], fraction: f64) -> f64 {
    let rank = (sorted.len() as f64 * fraction).ceil() as usize;
    sorted
        .get(rank.saturating_sub(1))
        .copied()
        .unwrap_or_default()
}

fn sorted(times: impl Iterator<Item = f64>) -> Vec<f64> {
    let mut times: Vec<f64> = times.collect();
    times.sort_by(f64::total_cmp);
    times
}

fn failures<'a>(samples: impl Iterator<Item = &'a Sample>) -> usize {
    samples
        .filter(|sample| !sample.outcome.is_success())
        .count()
}

fn sending_rate(sends: &[f64]) -> Option<f64> {
    let first = sends.iter().copied().reduce(f64::min)?;
    let last = sends.iter().copied().reduce(f64::max)?;
    (last > first).then(|| (sends.len() - 1) as f64 / (last - first))
}

fn moments(sends: &[f64], samples: &[Sample], plan: &Plan, elapsed: f64) -> Vec<Moment> {
    let width = plan.moment_width();
    let finished = ((elapsed / width) as usize).min(plan.moment_count());
    let mut groups: Vec<Vec<&Sample>> = vec![Vec::new(); finished];
    for sample in samples {
        if let Some(group) = groups.get_mut((sample.sent_at / width) as usize) {
            group.push(sample);
        }
    }
    let mut sent = vec![0; finished];
    for send in sends {
        if let Some(sent) = sent.get_mut((send / width) as usize) {
            *sent += 1;
        }
    }
    groups
        .into_iter()
        .zip(sent)
        .enumerate()
        .map(|(ix, (group, sent))| Moment {
            from: ix as f64 * width,
            to: (ix + 1) as f64 * width,
            sent,
            failed: failures(group.iter().copied()),
            times: Times::of(&sorted(
                group.iter().filter_map(|sample| sample.response_time()),
            )),
        })
        .collect()
}

fn bands(sorted: &[f64], times: &Times) -> Vec<Band> {
    let step = round_step((times.p99 - times.fastest) / BANDS, BAND_STEPS);
    let start = (times.fastest / step).floor();
    let count = ((times.p99 / step).floor() - start) as usize + 1;
    let mut bands: Vec<Band> = (0..count)
        .map(|ix| Band {
            from: (start + ix as f64) * step,
            to: Some((start + ix as f64 + 1.) * step),
            count: 0,
        })
        .collect();
    let end = (start + count as f64) * step;
    let mut over = Band {
        from: end,
        to: None,
        count: 0,
    };
    for time in sorted {
        let ix = ((time / step).floor() - start) as usize;
        bands.get_mut(ix).unwrap_or(&mut over).count += 1;
    }
    if over.count > 0 {
        bands.push(over);
    }
    bands
}

pub fn axis_top(highest: f64) -> f64 {
    round_step(highest / AXIS_INTERVALS, AXIS_STEPS) * AXIS_INTERVALS
}

fn round_step(step: f64, factors: &[f64]) -> f64 {
    let step = step.max(SMALLEST_STEP);
    let scale = 10f64.powf(step.log10().floor());
    factors
        .iter()
        .map(|factor| factor * scale)
        .find(|rounded| *rounded >= step)
        .unwrap_or(step)
}

fn outcomes(samples: &[Sample]) -> Vec<OutcomeGroup> {
    let mut groups: BTreeMap<Outcome, OutcomeGroup> = BTreeMap::new();
    for sample in samples {
        let group = groups
            .entry(sample.outcome)
            .or_insert_with(|| OutcomeGroup {
                outcome: sample.outcome,
                count: 0,
                first_at: sample.sent_at,
                last_at: sample.sent_at,
                example: sample.detail.clone(),
            });
        group.count += 1;
        group.first_at = group.first_at.min(sample.sent_at);
        group.last_at = group.last_at.max(sample.sent_at);
    }
    let mut groups: Vec<OutcomeGroup> = groups.into_values().collect();
    groups.sort_by_key(|group| std::cmp::Reverse(group.count));
    groups
}
