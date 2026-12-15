use crate::ui::GhostButton;
use gpui_kit::base::{Toast as BaseToast, ToastTransitionStatus};
use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme, Icon, IconName, Sizable, StyledExt};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use std::rc::Rc;

#[derive(Clone, Copy)]
pub enum ToastVariant {
    Success,
    Error,
}

#[derive(Clone, Copy, PartialEq)]
pub enum ToastAction {
    OpenSettings,
}

impl ToastAction {
    pub fn label(self) -> &'static str {
        match self {
            Self::OpenSettings => "Open Settings",
        }
    }

    pub fn icon(self) -> IconName {
        match self {
            Self::OpenSettings => IconName::Settings,
        }
    }
}

use gpui_kit::IntoElement;
#[derive(IntoElement)]
pub struct Toast {
    variant: ToastVariant,
    message: SharedString,
    detail: Option<SharedString>,
    action: Option<ToastAction>,
    on_action: Option<Rc<dyn Fn(&mut Window, &mut App)>>,
    on_close: Option<Rc<dyn Fn(&mut Window, &mut App)>>,
}

impl Toast {
    pub fn success(msg: impl Into<SharedString>) -> Self {
        Self {
            variant: ToastVariant::Success,
            message: msg.into(),
            detail: None,
            action: None,
            on_action: None,
            on_close: None,
        }
    }
    pub fn error(msg: impl Into<SharedString>) -> Self {
        Self {
            variant: ToastVariant::Error,
            message: msg.into(),
            detail: None,
            action: None,
            on_action: None,
            on_close: None,
        }
    }

    pub fn action(
        mut self,
        action: Option<ToastAction>,
        on_action: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.action = action;
        self.on_action = Some(Rc::new(on_action));
        self
    }

    pub fn detail(mut self, detail: Option<SharedString>) -> Self {
        self.detail = detail;
        self
    }
    pub fn on_close(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for Toast {
    fn render(self, _w: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let foreground = theme.foreground;
        let muted = theme.muted_foreground;
        let hover_fill = theme.accent;
        let (icon, icon_color) = match self.variant {
            ToastVariant::Success => (IconName::CircleCheck, theme.success),
            ToastVariant::Error => (IconName::CircleX, theme.danger),
        };
        let on_close = self.on_close.clone();
        let on_action = self.on_action.clone();
        let wide = self.detail.is_some() || self.action.is_some();

        BaseToast::new("toast")
            .transition_status(ToastTransitionStatus::Present)
            .v_flex()
            .when(wide, |this| this.w(px(420.)))
            .when(!wide, |this| this.min_w(px(240.)).max_w(px(420.)))
            .when(wide, |this| this.p(px(16.)))
            .when(!wide, |this| this.px(px(12.)).py(px(8.)))
            .rounded_lg()
            .bg(theme.popover)
            .border_1()
            .border_color(theme.border)
            .shadow_lg()
            .child(
                div()
                    .h_flex()
                    .when(wide, |this| this.items_start())
                    .when(!wide, |this| this.items_center())
                    .gap(px(12.))
                    .child(Icon::new(icon).size_4().flex_none().text_color(icon_color))
                    .child(
                        div()
                            .v_flex()
                            .flex_1()
                            .min_w(px(0.))
                            .gap(px(4.))
                            .child(div().text_sm().text_color(foreground).child(self.message))
                            .when_some(self.detail, |this, detail| {
                                this.child(div().text_sm().text_color(muted).child(detail))
                            }),
                    )
                    .child(
                        Button::new("toast-close")
                            .flex_none()
                            .ghost_on_panel(cx)
                            .with_size(crate::ui::icon_button_size())
                            .icon(IconName::Close)
                            .text_color(muted)
                            .on_click(move |_, window, cx| {
                                if let Some(f) = on_close.clone() {
                                    f(window, cx);
                                }
                            }),
                    ),
            )
            .when_some(self.action, |this, action| {
                this.child(
                    div().h_flex().mt(px(8.)).child(
                        div()
                            .id("toast-action")
                            .h_flex()
                            .items_center()
                            .gap(px(8.))
                            .ml(px(-6.))
                            .px(px(6.))
                            .py(px(4.))
                            .rounded(px(4.))
                            .cursor_pointer()
                            .text_sm()
                            .text_color(muted)
                            .hover(|this| this.bg(hover_fill).text_color(foreground))
                            .child(Icon::new(action.icon()).size_4())
                            .child(action.label())
                            .on_click(move |_, window, cx| {
                                if let Some(f) = on_action.clone() {
                                    f(window, cx);
                                }
                            }),
                    ),
                )
            })
    }
}
