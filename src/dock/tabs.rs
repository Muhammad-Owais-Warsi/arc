use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::base::dock::{DockArea, Panel, PanelEvent, PanelId, PanelView};
use gpui_kit::component::ActiveTheme;
use gpui_kit::*;

use crate::dock::skin::TabChrome;
use crate::ui::Choice;

pub trait Playground: Panel {
    fn tab_label(&self, cx: &App) -> SharedString;

    fn tab_prefix(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> Option<AnyElement> {
        None
    }

    fn tab_suffix(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> Option<AnyElement> {
        None
    }

    fn has_unsaved_changes(&self, _cx: &App) -> bool {
        false
    }

    fn saves_itself_on_close(&self, _cx: &App) -> bool {
        false
    }

    fn save_changes(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {}

    fn discard_changes(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {}

    fn tab_chrome(&mut self, window: &mut Window, cx: &mut Context<Self>) -> TabChrome {
        TabChrome {
            prefix: self.tab_prefix(window, cx),
            label: self.tab_label(cx),
            suffix: self.tab_suffix(window, cx),
        }
    }
}

pub trait PlaygroundHandle {
    fn tab_label(&self, cx: &App) -> SharedString;
    fn tab_chrome(&self, window: &mut Window, cx: &mut App) -> TabChrome;
    fn panel_id(&self, cx: &App) -> PanelId;
    fn view(&self) -> AnyView;
    fn clone_box(&self) -> Box<dyn PlaygroundHandle>;
}

impl<T: Playground> PlaygroundHandle for Entity<T> {
    fn tab_label(&self, cx: &App) -> SharedString {
        self.read(cx).tab_label(cx)
    }

    fn tab_chrome(&self, window: &mut Window, cx: &mut App) -> TabChrome {
        self.update(cx, |this, cx| this.tab_chrome(window, cx))
    }

    fn panel_id(&self, _cx: &App) -> PanelId {
        PanelId::from(self.entity_id())
    }

    fn view(&self) -> AnyView {
        self.clone().into()
    }

    fn clone_box(&self) -> Box<dyn PlaygroundHandle> {
        Box::new(self.clone())
    }
}

// ---------------------------------------------------------------------------
// TabChromeRegistry: panel_name -> chrome fn. The skin asks the registry,
// never host types, so new tab kinds plug in with one `register` call and
// unknown panels fall back to a plain name label.
// ---------------------------------------------------------------------------

/// panel_name of the invisible keep-alive panel. The skin filters it out
/// of strips by name (not by `visible()`) so base keeps counting it:
/// with it present, closing the last real tab stays legal and the group
/// survives with zero real tabs.
pub const KEEP_ALIVE_NAME: &str = "empty-tab";

type ChromeFn = Rc<dyn Fn(&Arc<dyn PanelView>, &mut Window, &mut App) -> TabChrome>;
type CanCloseFn = Rc<dyn Fn(&Arc<dyn PanelView>, &App) -> bool>;
type SaveFn = Rc<dyn Fn(&Arc<dyn PanelView>, &mut Window, &mut App)>;
type RemoveFn = Rc<dyn Fn(&Arc<dyn PanelView>, &Entity<DockArea>, &mut Window, &mut App) -> bool>;
type DiscardFn = Rc<dyn Fn(&Arc<dyn PanelView>, &mut Window, &mut App)>;
pub type CloseHook = Rc<dyn Fn(PanelId, &mut App)>;

pub struct TabChromeRegistry {
    items: HashMap<&'static str, ChromeFn>,
    closers: HashMap<&'static str, CanCloseFn>,
    removers: HashMap<&'static str, RemoveFn>,
    discarders: HashMap<&'static str, DiscardFn>,
    savers: HashMap<&'static str, SaveFn>,
    on_closed: Rc<RefCell<Option<CloseHook>>>,
}

impl Default for TabChromeRegistry {
    fn default() -> Self {
        Self {
            items: HashMap::new(),
            closers: HashMap::new(),
            removers: HashMap::new(),
            discarders: HashMap::new(),
            savers: HashMap::new(),
            on_closed: Rc::new(RefCell::new(None)),
        }
    }
}

impl TabChromeRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Drop a tab kind (its chrome + close guard) by name.
    pub fn unregister(&mut self, name: &'static str) {
        self.items.remove(name);
        self.closers.remove(name);
        self.removers.remove(name);
        self.discarders.remove(name);
        self.savers.remove(name);
    }

    pub fn clear(&mut self) {
        self.items.clear();
        self.closers.clear();
        self.removers.clear();
        self.discarders.clear();
        self.savers.clear();
    }

    pub fn set_close_hook(&self, hook: Option<CloseHook>) {
        *self.on_closed.borrow_mut() = hook;
    }

    pub fn register<T: Playground>(&mut self, name: &'static str) {
        let f: ChromeFn = Rc::new(|panel, window, cx| {
            panel
                .as_any()
                .downcast_ref::<Entity<T>>()
                .map(|e| e.update(cx, |this, cx| this.tab_chrome(window, cx)))
                .unwrap_or_else(|| TabChrome::label(panel.panel_name(cx)))
        });
        self.items.insert(name, f);
        let c: CanCloseFn = Rc::new(|panel, cx| {
            panel
                .as_any()
                .downcast_ref::<Entity<T>>()
                .map(|e| {
                    let tab = e.read(cx);
                    !tab.has_unsaved_changes(cx) || tab.saves_itself_on_close(cx)
                })
                .unwrap_or(true)
        });
        self.closers.insert(name, c);
        let d: DiscardFn = Rc::new(|panel, window, cx| {
            if let Some(e) = panel.as_any().downcast_ref::<Entity<T>>() {
                e.clone()
                    .update(cx, |this, cx| this.discard_changes(window, cx));
            }
        });
        self.discarders.insert(name, d);
        let s: SaveFn = Rc::new(|panel, window, cx| {
            if let Some(e) = panel.as_any().downcast_ref::<Entity<T>>() {
                e.clone().update(cx, |this, cx| this.save_changes(window, cx));
            }
        });
        self.savers.insert(name, s);
        // Typed removal through the public DockArea API, which (unlike the
        // group's close path) is not gated on the area lock — the lock
        // exists to forbid splits, not to trap tabs.
        let notify = self.on_closed.clone();
        let r: RemoveFn = Rc::new(move |panel, area, window, cx| {
            panel
                .as_any()
                .downcast_ref::<Entity<T>>()
                .map(|e| {
                    let pid = PanelId::from(e.entity_id());
                    area.update(cx, |area, cx| {
                        area.remove_panel(e.clone(), window, cx);
                    });
                    if let Some(hook) = notify.borrow().clone() {
                        hook(pid, cx);
                    }
                    true
                })
                .unwrap_or(false)
        });
        self.removers.insert(name, r);
    }

    pub fn chrome(
        &self,
        panel: &Arc<dyn PanelView>,
        window: &mut Window,
        cx: &mut App,
    ) -> TabChrome {
        self.items
            .get(panel.panel_name(cx))
            .map(|f| f(panel, window, cx))
            .unwrap_or_else(|| TabChrome::label(panel.panel_name(cx)))
    }

    /// Dirty guard for the strip close button. Unregistered types pass.
    pub fn can_close(&self, panel: &Arc<dyn PanelView>, cx: &App) -> bool {
        self.closers
            .get(panel.panel_name(cx))
            .map(|f| f(panel, cx))
            .unwrap_or(true)
    }

    pub fn save(&self, panel: &Arc<dyn PanelView>, window: &mut Window, cx: &mut App) {
        if let Some(f) = self.savers.get(panel.panel_name(cx)) {
            f(panel, window, cx);
        }
    }

    pub fn discard(&self, panel: &Arc<dyn PanelView>, window: &mut Window, cx: &mut App) {
        if let Some(f) = self.discarders.get(panel.panel_name(cx)) {
            f(panel, window, cx);
        }
    }

    /// Remove a tab through its registered remover. Returns false when the
    /// panel kind is unknown (nothing removed).
    pub fn close_panel(
        &self,
        panel: &Arc<dyn PanelView>,
        area: &Entity<DockArea>,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        self.removers
            .get(panel.panel_name(cx))
            .map(|f| f(panel, area, window, cx))
            .unwrap_or(false)
    }
}

// ---------------------------------------------------------------------------
// EmptyTab: invisible keep-alive panel. Appended LAST in center tab groups
// so a group with zero real tabs survives normalization: the strip keeps
// rendering (with its empty state + [+]) instead of the pane vanishing.
// The skin filters invisible panels out of the strip; indices are base
// indices and stay stable.
// ---------------------------------------------------------------------------

pub struct EmptyTab {
    focus: FocusHandle,
    hint: SharedString,
}

impl EmptyTab {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
            hint: "".into(),
        }
    }

    pub fn with_hint(hint: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
            hint: hint.into(),
        }
    }
}

impl Panel for EmptyTab {
    fn panel_name(&self) -> &'static str {
        KEEP_ALIVE_NAME
    }

    // Deliberately VISIBLE: base counts visible panels for its
    // last-panel/draggable/close rules, so only a counted keep-alive keeps
    // closing the last real tab legal. The skin filters it out of strips
    // by name and it renders Empty, so users never see it.
    fn closable(&self, _cx: &App) -> bool {
        false
    }

    fn zoomable(&self, _cx: &App) -> bool {
        false
    }
}

impl EventEmitter<PanelEvent> for EmptyTab {}

impl Focusable for EmptyTab {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for EmptyTab {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .bg(cx.theme().title_bar)
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_2()
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.hint.clone()),
            )
    }
}

pub fn close_asking(
    registry: Rc<TabChromeRegistry>,
    panel: Arc<dyn PanelView>,
    area: Entity<DockArea>,
    after: Rc<dyn Fn(&mut Window, &mut App)>,
    window: &mut Window,
    cx: &mut App,
) {
    if registry.can_close(&panel, cx) {
        registry.close_panel(&panel, &area, window, cx);
        after(window, cx);
        return;
    }
    let label = registry.chrome(&panel, window, cx).label;
    let saving = (registry.clone(), panel.clone(), area.clone(), after.clone());
    crate::ui::prompt(
        window,
        cx,
        format!("Save changes to \u{201c}{label}\u{201d}?"),
        Some("Your changes will be lost if you don't save them.".into()),
        vec![
            Choice::new("Save", move |window, cx| {
                let (registry, panel, area, after) = &saving;
                registry.save(panel, window, cx);
                if registry.can_close(panel, cx) {
                    registry.close_panel(panel, area, window, cx);
                    after(window, cx);
                }
            }),
            Choice::new("Don't Save", move |window, cx| {
                registry.discard(&panel, window, cx);
                registry.close_panel(&panel, &area, window, cx);
                after(window, cx);
            }),
            Choice::cancel(),
        ],
    );
}
