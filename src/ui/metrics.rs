
pub mod radius {
    pub const NONE: f32 = 0.;
    pub const XS: f32 = 2.;
    pub const SM: f32 = 4.;
    pub const MD: f32 = 6.;
    pub const LG: f32 = 8.;
    pub const XL: f32 = 12.;
    pub const XXL: f32 = 16.;
    pub const XXXL: f32 = 24.;
}

pub mod space {
    pub const BASE_00: f32 = 0.;
    pub const BASE_01: f32 = 1.;
    pub const BASE_02: f32 = 2.;
    pub const BASE_03: f32 = 3.;
    pub const BASE_04: f32 = 4.;
    pub const BASE_06: f32 = 6.;
    pub const BASE_08: f32 = 8.;
    pub const BASE_12: f32 = 12.;
    pub const BASE_16: f32 = 16.;
    pub const BASE_20: f32 = 20.;
    pub const BASE_24: f32 = 24.;
    pub const BASE_32: f32 = 32.;
    pub const BASE_40: f32 = 40.;
    pub const BASE_48: f32 = 48.;
}

pub mod button {
    use super::{radius, space, text};
    use gpui_kit::{Rems, rems};

    pub const HEIGHT_LARGE: f32 = 32.;
    pub const HEIGHT_MEDIUM: f32 = 28.;
    pub const HEIGHT_DEFAULT: f32 = 22.;
    pub const HEIGHT_COMPACT: f32 = 18.;
    pub const HEIGHT_NONE: f32 = 16.;
    pub const SHORTCUT_TEXT: f32 = 10.;

    pub const PAD_X_LARGE: f32 = space::BASE_08;
    pub const PAD_X_MEDIUM: f32 = space::BASE_08;
    pub const PAD_X_DEFAULT: f32 = space::BASE_04;
    pub const PAD_X_COMPACT: f32 = space::BASE_04;
    pub const PAD_X_NONE: f32 = 1.;

    pub const GAP: f32 = space::BASE_04;

    pub const RADIUS: f32 = radius::SM;
    pub const BORDER: f32 = 1.;

    pub fn size() -> Rems {
        rems(HEIGHT_DEFAULT / text::UI_BASE)
    }

    pub fn bare_size() -> Rems {
        rems(HEIGHT_NONE / text::UI_BASE)
    }

    pub fn spacing() -> Rems {
        rems(GAP / text::UI_BASE)
    }
}

pub mod tab {
    use super::{radius, space, text};
    use gpui_kit::{Rems, rems};

    pub const HEIGHT: f32 = space::BASE_32;
    pub const CONTENT_HEIGHT: f32 = HEIGHT - 1.;
    pub const PAD_X: f32 = space::BASE_04;
    pub const GAP: f32 = space::BASE_04;
    pub const START_SLOT: f32 = 12.;
    pub const END_SLOT: f32 = 14.;
    pub const BORDER: f32 = 1.;
    pub const RADIUS: f32 = radius::NONE;

    pub fn height() -> Rems {
        rems(HEIGHT / text::UI_BASE)
    }
}

pub mod popover {
    use super::radius;

    pub const RADIUS: f32 = radius::LG;
    pub const BORDER: f32 = 1.;
}

pub mod shadow {
    pub const ELEVATED: [(f32, f32, f32, f32); 2] = [
        (2., 3., 0.12, 0.12),
        (1., 0., 0.03, 0.06),
    ];

    pub const MODAL: [(f32, f32, f32, f32); 4] = [
        (2., 3., 0.06, 0.12),
        (3., 6., 0.06, 0.08),
        (6., 12., 0.04, 0.04),
        (1., 0., 0.04, 0.12),
    ];
}

pub mod text {
    pub const LARGE: f32 = 16.;
    pub const DEFAULT: f32 = 14.;
    pub const SMALL: f32 = 12.;
    pub const XSMALL: f32 = 10.;
    pub const UI_BASE: f32 = 16.;
}

pub fn scaled(base_px: f32, ui_font_size: f32) -> f32 {
    base_px * (ui_font_size / text::UI_BASE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn button_radius_is_sm_which_is_four_not_two() {
        assert_eq!(button::RADIUS, 4.);
        assert_eq!(radius::XS, 2.);
        assert!(button::RADIUS > radius::XS);
    }

    #[test]
    fn tabs_are_square() {
        assert_eq!(tab::RADIUS, 0.);
    }

    #[test]
    fn popovers_round_more_than_buttons() {
        assert_eq!(popover::RADIUS, 8.);
        assert!(popover::RADIUS > button::RADIUS);
    }

    #[test]
    fn tab_content_is_one_px_shorter_than_its_container() {
        assert_eq!(tab::CONTENT_HEIGHT, tab::HEIGHT - 1.);
        assert_eq!(tab::HEIGHT, 32.);
    }

    #[test]
    fn button_heights_descend_across_the_scale() {
        let hs = [
            button::HEIGHT_LARGE,
            button::HEIGHT_MEDIUM,
            button::HEIGHT_DEFAULT,
            button::HEIGHT_COMPACT,
            button::HEIGHT_NONE,
        ];
        assert!(hs.windows(2).all(|w| w[0] > w[1]), "got {hs:?}");
    }

    #[test]
    fn scaling_tracks_the_sixteen_px_rem_base() {
        assert_eq!(scaled(32., 16.), 32.);
        assert_eq!(scaled(32., 8.), 16.);
    }

    #[test]
    fn panels_cast_no_shadow_but_modals_stack_four() {
        assert_eq!(shadow::MODAL.len(), 4);
        assert_eq!(shadow::ELEVATED.len(), 2);
    }
}
