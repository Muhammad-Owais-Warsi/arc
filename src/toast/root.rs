use gpui_kit::IntoElement;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use std::time::Duration;

use super::view::{Toast, ToastAction, ToastVariant};

#[derive(Clone)]
pub struct ToastData {
    pub variant: ToastVariant,
    pub message: SharedString,
    pub detail: Option<SharedString>,
    pub action: Option<ToastAction>,
    pub placement: Anchor,
}

pub struct ToastRoot {
    pub(crate) current: Option<ToastData>,
    seq: u64,
}

pub struct GlobalToastRoot(pub Entity<ToastRoot>);

impl Global for GlobalToastRoot {}

impl ToastRoot {
    pub fn new() -> Self {
        Self {
            current: None,
            seq: 0,
        }
    }

    pub fn show(cx: &mut App, variant: ToastVariant, message: SharedString) {
        Self::show_placed(cx, variant, message, None, None, Self::anchor_for(variant));
    }

    fn anchor_for(variant: ToastVariant) -> Anchor {
        match variant {
            ToastVariant::Error => Anchor::BottomRight,
            ToastVariant::Success | ToastVariant::Info => Anchor::BottomCenter,
        }
    }

    pub fn show_detail(
        cx: &mut App,
        variant: ToastVariant,
        message: SharedString,
        detail: SharedString,
    ) {
        Self::show_placed(
            cx,
            variant,
            message,
            Some(detail),
            None,
            Self::anchor_for(variant),
        );
    }

    pub fn show_action(
        cx: &mut App,
        variant: ToastVariant,
        message: SharedString,
        detail: SharedString,
        action: ToastAction,
    ) {
        Self::show_placed(
            cx,
            variant,
            message,
            Some(detail),
            Some(action),
            Self::anchor_for(variant),
        );
    }

    pub fn show_choice(
        cx: &mut App,
        variant: ToastVariant,
        message: SharedString,
        action: ToastAction,
    ) {
        let placement = Anchor::BottomRight;
        Self::show_placed(cx, variant, message, None, Some(action), placement);
    }

    pub fn show_placed(
        cx: &mut App,
        variant: ToastVariant,
        message: SharedString,
        detail: Option<SharedString>,
        action: Option<ToastAction>,
        placement: Anchor,
    ) {
        let Some(global) = cx.try_global::<GlobalToastRoot>() else {
            return;
        };
        let entity = global.0.clone();
        let has_choice = action.is_some();
        let seq = entity.update(cx, |this, cx| {
            this.seq = this.seq.wrapping_add(1);
            this.current = Some(ToastData {
                variant,
                message,
                detail,
                action,
                placement,
            });
            cx.notify();
            this.seq
        });

        if has_choice || matches!(variant, ToastVariant::Error) {
            return;
        }
        cx.spawn(async move |cx| {
            cx.background_executor()
                .timer(Duration::from_secs(4))
                .await;
            let _ = entity.update(cx, |this, cx| {
                if this.seq == seq {
                    this.current = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub fn hide(cx: &mut App) {
        let entity = cx
            .try_global::<GlobalToastRoot>()
            .map(|global| global.0.clone());
        if let Some(entity) = entity {
            entity.update(cx, |this, cx| {
                this.current = None;
                cx.notify();
            });
        }
    }

    pub fn overlay(cx: &mut App) -> AnyElement {
        let current = cx
            .try_global::<GlobalToastRoot>()
            .and_then(|global| global.0.read(cx).current.clone());
        let Some(data) = current else {
            return Empty.into_any_element();
        };
        let placement = data.placement;
        div()
            .absolute()
            .size_full()
            .child(
                div()
                    .absolute()
                    .when(placement == Anchor::TopLeft, |this| {
                        this.top_6().left_6().flex().justify_start()
                    })
                    .when(placement == Anchor::TopCenter, |this| {
                        this.top_6().left_0().right_0().flex().justify_center()
                    })
                    .when(placement == Anchor::TopRight, |this| {
                        this.top_6().right_6().flex().justify_end()
                    })
                    .when(placement == Anchor::BottomLeft, |this| {
                        this.bottom_6().left_6().flex().justify_start()
                    })
                    .when(placement == Anchor::BottomCenter, |this| {
                        this.bottom_6().left_0().right_0().flex().justify_center()
                    })
                    .when(placement == Anchor::BottomRight, |this| {
                        this.bottom_6().right_6().flex().justify_end()
                    })
                    .when(placement == Anchor::LeftCenter, |this| {
                        this.left_6().top_0().bottom_0().flex().items_center()
                    })
                    .when(placement == Anchor::RightCenter, |this| {
                        this.right_6().top_0().bottom_0().flex().items_center()
                    })
                    .when_some(Some(data), |el, data| {
                        let toast = match data.variant {
                            ToastVariant::Success => Toast::success(data.message.clone()),
                            ToastVariant::Info => Toast::info(data.message.clone()),
                            ToastVariant::Error => Toast::error(data.message.clone()),
                        }
                        .detail(data.detail.clone())
                        .action(data.action, move |window, cx| {
                            if let Some(action) = data.action {
                                Self::hide(cx);
                                action.dispatch(window, cx);
                            }
                        });
                        el.child(toast.on_close(|_, cx| {
                            Self::hide(cx);
                        }))
                    }),
            )
            .into_any_element()
    }
}
