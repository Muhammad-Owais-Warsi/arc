use gpui_kit::*;

use crate::stress::scroll::{Reach, share};

pub(super) fn joined_scroll(
    page: &ScrollHandle,
    inner: &ScrollHandle,
    content: impl IntoElement,
) -> Div {
    div()
        .relative()
        .flex()
        .min_h_0()
        .child(wheel_listener(page, inner))
        .child(content)
}

fn wheel_listener(page: &ScrollHandle, inner: &ScrollHandle) -> impl IntoElement + use<> {
    let (page, inner) = (page.clone(), inner.clone());
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |_, hitbox, window, _| {
            let view = window.current_view();
            window.on_mouse_event(move |event: &ScrollWheelEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture || !hitbox.should_handle_scroll(window) {
                    return;
                }
                let delta = event.delta.pixel_delta(window.line_height()).y;
                let shares = share(delta.into(), reach(&page), reach(&inner));
                shift(&page, shares.page);
                shift(&inner, shares.inner);
                cx.stop_propagation();
                cx.notify(view);
            });
        },
    )
    .absolute()
    .size_full()
}

fn reach(handle: &ScrollHandle) -> Reach {
    let above = -f32::from(handle.offset().y);
    Reach {
        above: above.max(0.),
        below: (f32::from(handle.max_offset().y) - above).max(0.),
    }
}

fn shift(handle: &ScrollHandle, distance: f32) {
    let offset = handle.offset();
    handle.set_offset(point(offset.x, offset.y + px(distance)));
}
