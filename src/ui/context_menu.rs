use gpui_kit::component::menu::ShowContextMenu;
use gpui_kit::*;

use super::menu::Menu;

const WINDOW_MARGIN: Pixels = px(8.);

struct OpenedMenu {
    menu: Entity<Menu>,
    position: Point<Pixels>,
    _dismissed: Subscription,
}

#[derive(Default)]
pub struct ContextMenuLayer {
    opened: Option<OpenedMenu>,
}

struct GlobalContextMenuLayer(Entity<ContextMenuLayer>);

impl Global for GlobalContextMenuLayer {}

impl ContextMenuLayer {
    pub fn init(cx: &mut App) {
        let layer = cx.new(|_| Self::default());
        cx.set_global(GlobalContextMenuLayer(layer));
    }

    pub fn element(cx: &App) -> Option<AnyElement> {
        cx.try_global::<GlobalContextMenuLayer>()
            .map(|layer| layer.0.clone().into_any_element())
    }

    fn open(
        position: Point<Pixels>,
        build: &dyn Fn(Menu, &mut Window, &mut App) -> Menu,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(layer) = cx
            .try_global::<GlobalContextMenuLayer>()
            .map(|layer| layer.0.clone())
        else {
            return;
        };
        let returns_to = layer.read(cx).focus_to_restore(window, cx);
        let built = build(Menu::new(returns_to, cx), window, cx);
        let menu = cx.new(|_| built);
        menu.focus_handle(cx).focus(window, cx);
        layer.update(cx, |layer, cx| {
            let dismissed = cx.subscribe(&menu, |layer, menu, _: &DismissEvent, cx| {
                layer.opened.take_if(|opened| opened.menu == menu);
                cx.notify();
            });
            layer.opened = Some(OpenedMenu {
                menu,
                position,
                _dismissed: dismissed,
            });
            cx.notify();
        });
    }

    fn focus_to_restore(&self, window: &Window, cx: &App) -> Option<FocusHandle> {
        let focused = window.focused(cx);
        match &self.opened {
            Some(opened) if focused == Some(opened.menu.focus_handle(cx)) => {
                opened.menu.read(cx).returns_to()
            }
            _ => focused,
        }
    }
}

impl Render for ContextMenuLayer {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .absolute()
            .children(self.opened.as_ref().map(|opened| {
                deferred(
                    anchored()
                        .position(opened.position)
                        .snap_to_window_with_margin(WINDOW_MARGIN)
                        .child(opened.menu.clone()),
                )
                .with_priority(1)
            }))
    }
}

pub trait RightClickMenu: InteractiveElement + Sized {
    fn right_click_menu(
        mut self,
        build: impl Fn(Menu, &mut Window, &mut App) -> Menu + Clone + 'static,
    ) -> Self {
        let build_from_keyboard = build.clone();
        let interactivity = self.interactivity();
        interactivity.on_mouse_down(MouseButton::Right, move |event, window, cx| {
            cx.stop_propagation();
            ContextMenuLayer::open(event.position, &build, window, cx);
        });
        interactivity.on_action(move |_: &ShowContextMenu, window, cx| {
            ContextMenuLayer::open(window.mouse_position(), &build_from_keyboard, window, cx);
        });
        self
    }
}

impl<E: InteractiveElement> RightClickMenu for E {}
