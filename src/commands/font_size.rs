use std::ops::RangeInclusive;

pub const SIZES: RangeInclusive<f32> = 8.0..=72.0;

pub fn step(size: f32, by: f32) -> f32 {
    (size + by).clamp(*SIZES.start(), *SIZES.end())
}
