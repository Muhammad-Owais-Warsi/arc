
use super::ghost::panel_ghost;
use std::rc::Rc;

use gpui_kit::component::ActiveTheme;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{Sizable, StyledExt};
use gpui_kit::*;

use crate::overlay::{OverlayRequest, OverlayRoot};
use crate::overlay::shell::OverlayPosition;

pub fn confirm(
    window: &mut Window,
    cx: &mut App,
    title: impl Into<SharedString>,
    body: impl Into<SharedString>,
    confirm_label: impl Into<SharedString>,
    on_confirm: impl Fn(&mut Window, &mut App) + 'static,
) {
    let title = title.into();
    let body = body.into();
    let confirm_label = confirm_label.into();
    let on_confirm: Rc<dyn Fn(&mut Window, &mut App)> = Rc::new(on_confirm);

    let foreground = cx.theme().foreground;
    let muted = cx.theme().muted_foreground;
    let border = cx.theme().border;
    let cancel_style = panel_ghost(cx);

    let content = Rc::new(move || {
        let on_confirm = on_confirm.clone();
        div()
            .v_flex()
            .child(
                div()
                    .v_flex()
                    .gap(px(8.))
                    .p(px(16.))
                    .child(div().text_color(foreground).child(title.clone()))
                    .child(div().text_sm().text_color(muted).child(body.clone())),
            )
            .child(
                div()
                    .h_flex()
                    .justify_end()
                    .gap(px(8.))
                    .px(px(16.))
                    .py(px(12.))
                    .border_t_1()
                    .border_color(border)
                    .child(
                        Button::new("confirm-cancel")
                            .custom(cancel_style)
                            .small()
                            .label("Cancel")
                            .on_click(|_, window, cx| {
                                OverlayRoot::hide(cx, window, true);
                            }),
                    )
                    .child(
                        Button::new("confirm-ok")
                            .danger()
                            .small()
                            .label(confirm_label.clone())
                            .on_click(move |_, window, cx| {
                                OverlayRoot::hide(cx, window, false);
                                on_confirm(window, cx);
                            }),
                    ),
            )
            .into_any_element()
    });

    OverlayRoot::show(
        cx,
        window,
        OverlayRequest {
            content,
            on_cancel: None,
            autofocus: None,
            width: px(380.),
            backdrop_closable: true,
            position: OverlayPosition::Center,
        },
    );
}
