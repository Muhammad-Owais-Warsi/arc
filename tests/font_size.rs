#[path = "../src/commands/font_size.rs"]
mod font_size;

use font_size::{SIZES, step};

#[test]
fn sizes_move_one_point_at_a_time() {
    assert_eq!(step(16., 1.), 17.);
    assert_eq!(step(16., -1.), 15.);
}

#[test]
fn sizes_stay_between_eight_and_seventy_two() {
    assert_eq!(step(*SIZES.start(), -1.), 8.);
    assert_eq!(step(*SIZES.end(), 1.), 72.);
    assert_eq!(step(3., 1.), 8.);
}
