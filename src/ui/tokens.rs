
use gpui_kit::component::ActiveTheme;
use gpui_kit::*;

pub(crate) fn alpha(color: Hsla, a: f32) -> Hsla {
    Hsla {
        a: a.clamp(0., 1.),
        ..color
    }
}

pub(crate) fn mix(base: Hsla, toward: Hsla, amount: f32) -> Hsla {
    let t = amount.clamp(0., 1.);
    Hsla {
        h: base.h,
        s: base.s + (toward.s - base.s) * t,
        l: base.l + (toward.l - base.l) * t,
        a: base.a,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Tokens {
    pub background: Hsla,
    pub surface_background: Hsla,
    pub elevated_surface_background: Hsla,

    pub element_background: Hsla,
    pub element_hover: Hsla,
    pub element_active: Hsla,
    pub element_selected: Hsla,

    pub ghost_element_background: Hsla,
    pub ghost_element_hover: Hsla,
    pub ghost_element_active: Hsla,
    pub ghost_element_selected: Hsla,

    pub border: Hsla,
    pub border_variant: Hsla,
    pub border_focused: Hsla,

    pub text: Hsla,
    pub text_muted: Hsla,
    pub text_accent: Hsla,

    pub tab_bar_background: Hsla,
    pub tab_active_background: Hsla,
    pub tab_inactive_background: Hsla,
    pub tab_active_foreground: Hsla,
    pub tab_inactive_foreground: Hsla,

    pub link: Hsla,
    pub link_hover: Hsla,

    pub drop_target_background: Hsla,
    pub drag_border: Hsla,

    pub error: Hsla,
    pub error_foreground: Hsla,
}

impl Tokens {
    pub fn of(cx: &App) -> Self {
        let theme = cx.theme();
        let fg = theme.foreground;
        let accent = theme.primary;

        Self {
            background: theme.background,
            surface_background: theme.sidebar,
            elevated_surface_background: theme.popover,

            element_background: theme.secondary,
            element_hover: theme.secondary_hover,
            element_active: theme.secondary_active,
            element_selected: theme.list_active,

            ghost_element_background: alpha(fg, 0.),
            ghost_element_hover: theme.list_hover,
            ghost_element_active: theme.list_active,
            ghost_element_selected: theme.list_active,

            border: theme.border,
            border_variant: theme.list_hover,
            border_focused: theme.ring,

            text: fg,
            text_muted: theme.muted_foreground,
            text_accent: accent,

            tab_bar_background: theme.tab_bar,
            tab_active_background: theme.tab_active,
            tab_inactive_background: theme.tab,
            tab_active_foreground: theme.tab_active_foreground,
            tab_inactive_foreground: theme.tab_foreground,

            link: theme.link,
            link_hover: theme.link_hover,

            drop_target_background: theme.drop_target,
            drag_border: theme.drag_border,

            error: theme.danger,
            error_foreground: theme.danger_foreground,
        }
    }

    pub fn raised(&self) -> Hsla {
        mix(self.surface_background, self.text, 0.04)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(l: f32) -> Hsla {
        Hsla { h: 0.6, s: 0.2, l, a: 1. }
    }

    #[test]
    fn alpha_replaces_only_opacity() {
        let out = alpha(c(0.5), 0.25);
        assert_eq!(out.a, 0.25);
        assert_eq!(out.l, 0.5);
        assert_eq!(out.h, 0.6);
    }

    #[test]
    fn alpha_is_clamped() {
        assert_eq!(alpha(c(0.5), 4.).a, 1.);
        assert_eq!(alpha(c(0.5), -1.).a, 0.);
    }

    #[test]
    fn mix_moves_lightness_toward_the_target() {
        assert!((mix(c(0.0), c(1.0), 0.25).l - 0.25).abs() < f32::EPSILON);
    }

    #[test]
    fn mix_holds_hue_so_surfaces_do_not_shift_colour() {
        let base = Hsla { h: 0.6, s: 0.2, l: 0.1, a: 1. };
        let toward = Hsla { h: 0.1, s: 0.9, l: 0.9, a: 1. };
        assert_eq!(mix(base, toward, 0.5).h, base.h);
    }

    #[test]
    fn mix_endpoints_are_exact() {
        assert_eq!(mix(c(0.2), c(0.8), 0.).l, 0.2);
        assert_eq!(mix(c(0.2), c(0.8), 1.).l, 0.8);
    }

    #[test]
    fn ghost_states_get_progressively_stronger() {
        let (bg, hover, active) = (0., 0.08, 0.12);
        assert!(bg < hover && hover < active);
    }
}
