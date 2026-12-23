
use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::ui::metrics::button as metrics;
use crate::ui::tokens::Tokens;

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum ButtonStyle {
    #[default]
    Ghost,
    Filled,
    Outlined,
    Transparent,
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum ButtonSize {
    Large,
    Medium,
    #[default]
    Default,
    Compact,
}

impl ButtonSize {
    pub fn height(self) -> f32 {
        match self {
            Self::Large => metrics::HEIGHT_LARGE,
            Self::Medium => metrics::HEIGHT_MEDIUM,
            Self::Default => metrics::HEIGHT_DEFAULT,
            Self::Compact => metrics::HEIGHT_COMPACT,
        }
    }

    pub fn pad_x(self) -> f32 {
        match self {
            Self::Large | Self::Medium => metrics::PAD_X_LARGE,
            Self::Default | Self::Compact => metrics::PAD_X_DEFAULT,
        }
    }
}

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    label: SharedString,
    style: ButtonStyle,
    size: ButtonSize,
    disabled: bool,
    selected: bool,
    full_width: bool,
    shortcut: Option<SharedString>,
    on_click: Option<ClickHandler>,
}

impl Button {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            style: ButtonStyle::default(),
            size: ButtonSize::default(),
            disabled: false,
            selected: false,
            full_width: false,
            shortcut: None,
            on_click: None,
        }
    }

    pub fn filled(mut self) -> Self {
        self.style = ButtonStyle::Filled;
        self
    }

    pub fn outlined(mut self) -> Self {
        self.style = ButtonStyle::Outlined;
        self
    }

    pub fn transparent(mut self) -> Self {
        self.style = ButtonStyle::Transparent;
        self
    }

    pub fn style(mut self, style: ButtonStyle) -> Self {
        self.style = style;
        self
    }

    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    pub fn compact(mut self) -> Self {
        self.size = ButtonSize::Compact;
        self
    }

    pub fn large(mut self) -> Self {
        self.size = ButtonSize::Large;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn full_width(mut self) -> Self {
        self.full_width = true;
        self
    }

    pub fn shortcut(mut self, keys: Option<String>) -> Self {
        self.shortcut = keys.map(SharedString::from);
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

fn backgrounds(style: ButtonStyle, selected: bool, t: &Tokens) -> (Hsla, Hsla, Hsla) {
    if selected {
        return match style {
            ButtonStyle::Filled => (t.element_selected, t.element_hover, t.element_active),
            _ => (
                t.ghost_element_selected,
                t.ghost_element_hover,
                t.ghost_element_active,
            ),
        };
    }
    match style {
        ButtonStyle::Ghost => (
            t.ghost_element_background,
            t.ghost_element_hover,
            t.ghost_element_active,
        ),
        ButtonStyle::Outlined => (t.element_background, t.ghost_element_hover, t.ghost_element_active),
        ButtonStyle::Filled => (t.element_background, t.element_hover, t.element_active),
        ButtonStyle::Transparent => (
            t.ghost_element_background,
            t.ghost_element_background,
            t.ghost_element_background,
        ),
    }
}

impl RenderOnce for Button {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = Tokens::of(cx);
        let (rest, hover, active) = backgrounds(self.style, self.selected, &t);

        let text = if self.disabled {
            t.text_muted
        } else if self.selected {
            t.text
        } else {
            match self.style {
                ButtonStyle::Transparent => t.text_muted,
                _ => t.text,
            }
        };

        let interactive = !self.disabled;
        let on_click = self.on_click;

        div()
            .id(self.id)
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .h(px(self.size.height()))
            .px(px(self.size.pad_x()))
            .gap(px(metrics::GAP))
            .rounded(px(metrics::RADIUS))
            .when(self.full_width, |this| this.w_full())
            .bg(rest)
            .text_color(text)
            .when(self.style == ButtonStyle::Outlined, |this| {
                this.border(px(metrics::BORDER)).border_color(t.border_variant)
            })
            .when(interactive, |this| {
                this.cursor_pointer()
                    .hover(|this| this.bg(hover))
                    .active(|this| this.bg(active))
            })
            .when(!interactive, |this| this.cursor_default())
            .when_some(
                on_click.filter(|_| interactive),
                |this, handler| {
                    this.on_click(move |event, window, cx| handler(event, window, cx))
                },
            )
            .child(self.label)
            .when_some(self.shortcut, |this, keys| {
                this.child(div().text_size(px(metrics::SHORTCUT_TEXT)).text_color(t.text_muted).child(keys))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_style_is_ghost_not_filled() {
        assert_eq!(ButtonStyle::default(), ButtonStyle::Ghost);
    }

    #[test]
    fn default_size_matches_zeds_22px() {
        assert_eq!(ButtonSize::default().height(), 22.);
    }

    #[test]
    fn large_sizes_get_wider_padding_than_small_ones() {
        assert!(ButtonSize::Large.pad_x() > ButtonSize::Default.pad_x());
        assert_eq!(ButtonSize::Default.pad_x(), ButtonSize::Compact.pad_x());
    }

    #[test]
    fn heights_descend_across_the_scale() {
        let hs = [
            ButtonSize::Large.height(),
            ButtonSize::Medium.height(),
            ButtonSize::Default.height(),
            ButtonSize::Compact.height(),
        ];
        assert!(hs.windows(2).all(|w| w[0] > w[1]), "got {hs:?}");
    }
}
