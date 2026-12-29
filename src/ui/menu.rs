use std::rc::Rc;

use gpui_kit::base::actions::{Cancel, Confirm, SelectDown, SelectLeft, SelectRight, SelectUp};
use gpui_kit::component::button::Button;
use gpui_kit::component::popover::{Popover, PopoverState};
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{ActiveTheme, Icon, Sizable, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::{GhostButton, external_mark};
use super::icons::IconName;
use super::shortcut::{Keys, shortcut_text};
use super::surface::FloatingSurface;
use crate::theme::UI_FONT;
use super::tokens::Tokens;

const KEY_CONTEXT: &str = "PopupMenu";
const TALLEST: f32 = 0.7;
const MIN_WIDTH: Pixels = px(200.);
const ROW_HEIGHT: Rems = rems(1.4375);
const HEADING_HEIGHT: Rems = rems(1.5);
const HEADING_WIDTH: Rems = rems(20.);
const WINDOW_MARGIN: Pixels = px(8.);

type Handler = Rc<dyn Fn(&mut Window, &mut App)>;
type StarHandler = Rc<dyn Fn(bool, &mut Window, &mut App)>;
type Builder = Rc<dyn Fn(Menu, &mut Window, &mut App) -> Menu>;

enum Entry {
    Separator,
    Heading(SharedString),
    Item(MenuItem),
}

pub struct MenuItem {
    label: SharedString,
    icon: Option<Icon>,
    checked: Option<bool>,
    shortcut: Option<Box<dyn Action>>,
    star: Option<Star>,
    is_disabled: bool,
    leaves_app: bool,
    handler: Handler,
    submenu: Option<Builder>,
}

pub struct LeaveSubmenu;

struct Star {
    is_on: bool,
    handler: StarHandler,
}

impl MenuItem {
    pub fn new(
        label: impl Into<SharedString>,
        handler: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            label: label.into(),
            icon: None,
            checked: None,
            shortcut: None,
            star: None,
            is_disabled: false,
            leaves_app: false,
            handler: Rc::new(handler),
            submenu: None,
        }
    }

    pub fn action(label: impl Into<SharedString>, action: Box<dyn Action>) -> Self {
        let dispatched = action.boxed_clone();
        let mut item = Self::new(label, move |window, cx| {
            window.dispatch_action(dispatched.boxed_clone(), cx);
        });
        item.shortcut = Some(action);
        item
    }

    pub fn submenu(
        label: impl Into<SharedString>,
        builder: impl Fn(Menu, &mut Window, &mut App) -> Menu + 'static,
    ) -> Self {
        let mut item = Self::new(label, |_, _| {});
        item.submenu = Some(Rc::new(builder));
        item
    }

    pub fn shortcut(mut self, action: Box<dyn Action>) -> Self {
        self.shortcut = Some(action);
        self
    }

    pub fn link(label: impl Into<SharedString>, url: impl Into<SharedString>) -> Self {
        let url = url.into();
        let mut item = Self::new(label, move |_, cx| cx.open_url(&url));
        item.leaves_app = true;
        item
    }

    pub fn checked(mut self, is_checked: bool) -> Self {
        self.checked = Some(is_checked);
        self
    }

    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn star(mut self, is_on: bool, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.star = Some(Star {
            is_on,
            handler: Rc::new(handler),
        });
        self
    }

    pub fn disabled(mut self, is_disabled: bool) -> Self {
        self.is_disabled = is_disabled;
        self
    }
}

pub struct Menu {
    entries: Vec<Entry>,
    selected: Option<usize>,
    focus: FocusHandle,
    returns_to: Option<FocusHandle>,
    shortcut_context: Option<&'static str>,
    open_submenu: Option<(usize, Entity<Menu>)>,
    nested: bool,
    hovered: bool,
    footer_from: Option<usize>,
    scroll: ScrollHandle,
}

impl Menu {
    pub fn new(returns_to: Option<FocusHandle>, cx: &mut App) -> Self {
        Self {
            entries: Vec::new(),
            selected: None,
            focus: cx.focus_handle(),
            returns_to,
            shortcut_context: None,
            open_submenu: None,
            nested: false,
            hovered: false,
            footer_from: None,
            scroll: ScrollHandle::new(),
        }
    }

    pub fn returns_to(&self) -> Option<FocusHandle> {
        self.returns_to.clone()
    }

    pub fn returning_to(mut self, focus: FocusHandle) -> Self {
        self.returns_to = Some(focus);
        self
    }

    pub fn shortcuts_in(mut self, context: &'static str) -> Self {
        self.shortcut_context = Some(context);
        self
    }

    pub fn heading(mut self, label: impl Into<SharedString>) -> Self {
        self.entries.push(Entry::Heading(label.into()));
        self
    }

    pub fn separator(mut self) -> Self {
        self.entries.push(Entry::Separator);
        self
    }

    pub fn footer(mut self) -> Self {
        self.footer_from = Some(self.entries.len());
        self
    }

    pub fn item(mut self, item: MenuItem) -> Self {
        self.entries.push(Entry::Item(item));
        self
    }

    fn choosable(&self) -> impl DoubleEndedIterator<Item = usize> {
        self.entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| matches!(entry, Entry::Item(item) if !item.is_disabled))
            .map(|(ix, _)| ix)
    }

    fn select_next(&mut self, _: &SelectDown, _: &mut Window, cx: &mut Context<Self>) {
        let after = self.selected;
        let next = self
            .choosable()
            .find(|ix| after.is_none_or(|after| *ix > after))
            .or_else(|| self.choosable().next());
        self.select(next, cx);
    }

    fn select_previous(&mut self, _: &SelectUp, _: &mut Window, cx: &mut Context<Self>) {
        let before = self.selected;
        let previous = self
            .choosable()
            .rfind(|ix| before.is_none_or(|before| *ix < before))
            .or_else(|| self.choosable().next_back());
        self.select(previous, cx);
    }

    fn select(&mut self, ix: Option<usize>, cx: &mut Context<Self>) {
        self.selected = ix;
        if let Some(ix) = ix.filter(|ix| self.footer_from.is_none_or(|footer| *ix < footer)) {
            self.scroll.scroll_to_item(ix);
        }
        cx.notify();
    }

    fn confirm(&mut self, _: &Confirm, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(ix) = self.selected {
            self.choose(ix, window, cx);
        }
    }

    fn choose(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Entry::Item(item)) = self.entries.get(ix) else {
            return;
        };
        if item.submenu.is_some() {
            self.open_submenu(ix, true, window, cx);
            return;
        }
        let handler = item.handler.clone();
        self.close(window, cx);
        window.defer(cx, move |window, cx| handler(window, cx));
    }

    fn open_submenu(&mut self, ix: usize, focused: bool, window: &mut Window, cx: &mut Context<Self>) {
        let submenu = match &self.open_submenu {
            Some((open, submenu)) if *open == ix => submenu.clone(),
            _ => {
                let Some(Entry::Item(MenuItem { submenu: Some(builder), .. })) = self.entries.get(ix) else {
                    return;
                };
                let mut built = builder(Menu::new(None, cx), window, cx);
                built.nested = true;
                built.shortcut_context = self.shortcut_context;
                let submenu = cx.new(|_| built);
                cx.subscribe_in(&submenu, window, |this, _, _: &DismissEvent, window, cx| {
                    this.close(window, cx);
                })
                .detach();
                cx.subscribe_in(&submenu, window, |this, _, _: &LeaveSubmenu, window, cx| {
                    this.close_submenu(window, cx);
                })
                .detach();
                self.open_submenu = Some((ix, submenu.clone()));
                submenu
            }
        };
        self.selected = Some(ix);
        if focused {
            submenu.update(cx, |submenu, cx| {
                let first = submenu.choosable().next();
                submenu.selected = first;
                cx.notify();
            });
            submenu.focus_handle(cx).focus(window, cx);
        }
        cx.notify();
    }

    fn close_submenu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.open_submenu.take().is_some() {
            self.focus.focus(window, cx);
            cx.notify();
        }
    }

    fn step_in(&mut self, _: &SelectRight, window: &mut Window, cx: &mut Context<Self>) {
        let opens = self.selected.filter(|ix| {
            matches!(self.entries.get(*ix), Some(Entry::Item(item)) if item.submenu.is_some())
        });
        match opens {
            Some(ix) => self.open_submenu(ix, true, window, cx),
            None => cx.propagate(),
        }
    }

    fn step_out(&mut self, _: &SelectLeft, _: &mut Window, cx: &mut Context<Self>) {
        if self.nested {
            cx.emit(LeaveSubmenu);
        } else {
            cx.propagate();
        }
    }

    fn cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.nested {
            cx.emit(LeaveSubmenu);
        } else {
            self.close(window, cx);
        }
    }

    fn render_submenu(&self, ix: usize) -> Option<AnyElement> {
        let (open, submenu) = self.open_submenu.as_ref()?;
        if *open != ix {
            return None;
        }
        let list = anchored()
            .snap_to_window_with_margin(WINDOW_MARGIN)
            .child(div().pl_2().mt_neg_1().child(submenu.clone()));
        Some(div().absolute().top_0().right_0().child(deferred(list)).into_any_element())
    }

    fn toggle_star(&mut self, chosen: usize, window: &mut Window, cx: &mut Context<Self>) {
        let mut toggled = None;
        for (ix, entry) in self.entries.iter_mut().enumerate() {
            if let Entry::Item(MenuItem { star: Some(star), .. }) = entry {
                star.is_on = ix == chosen && !star.is_on;
                if ix == chosen {
                    toggled = Some((star.handler.clone(), star.is_on));
                }
            }
        }
        if let Some((handler, is_on)) = toggled {
            handler(is_on, window, cx);
        }
        cx.notify();
    }

    fn render_star(&self, ix: usize, star: &Star, cx: &mut Context<Self>) -> impl IntoElement {
        let (icon, color, hint) = if star.is_on {
            (IconName::StarFilled, cx.theme().primary, "Remove as Default")
        } else {
            (IconName::Star, cx.theme().muted_foreground, "Make Default")
        };
        Button::new(("menu-star", ix))
            .ghost_on_panel(cx)
            .xsmall()
            .icon(Icon::new(icon).text_color(color))
            .tooltip(hint)
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                this.toggle_star(ix, window, cx);
            }))
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(focus) = &self.returns_to {
            window.focus(focus, cx);
        }
        cx.emit(DismissEvent);
    }

    fn shortcut_for(&self, action: &dyn Action, window: &Window) -> Option<String> {
        let binding = match (self.shortcut_context, &self.returns_to) {
            (Some(context), _) => KeyContext::parse(context).ok().and_then(|context| {
                window.highest_precedence_binding_for_action_in_context(action, context)
            }),
            (None, Some(focus)) => window.highest_precedence_binding_for_action_in(action, focus),
            (None, None) => window.highest_precedence_binding_for_action(action),
        }?;
        let chord: Vec<Keys> = binding
            .keystrokes()
            .iter()
            .map(|keystroke| {
                let held = keystroke.modifiers();
                Keys {
                    control: held.control,
                    alt: held.alt,
                    shift: held.shift,
                    platform: held.platform,
                    key: keystroke.key().to_string(),
                }
            })
            .collect();
        Some(shortcut_text(&chord, cfg!(target_os = "macos")))
    }

    fn render_item(
        &self,
        ix: usize,
        item: &MenuItem,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let shortcut = item
            .shortcut
            .as_ref()
            .and_then(|action| self.shortcut_for(action.as_ref(), window));
        h_flex()
            .id(ix)
            .flex_none()
            .h(ROW_HEIGHT)
            .px_1p5()
            .gap_1p5()
            .rounded_sm()
            .relative()
            .when(self.selected == Some(ix), |this| this.bg(cx.theme().accent))
            .when(item.is_disabled, |this| this.text_color(muted))
            .when(!item.is_disabled, |this| {
                this.on_hover(cx.listener(move |this, is_hovered, window, cx| {
                    if *is_hovered {
                        this.selected = Some(ix);
                        let opens = matches!(this.entries.get(ix), Some(Entry::Item(item)) if item.submenu.is_some());
                        if opens {
                            this.open_submenu(ix, false, window, cx);
                        } else {
                            this.close_submenu(window, cx);
                        }
                    } else if this.selected == Some(ix)
                        && !this.open_submenu.as_ref().is_some_and(|(open, _)| *open == ix)
                    {
                        this.selected = None;
                    }
                    cx.notify();
                }))
                .on_click(cx.listener(move |this, _, window, cx| this.choose(ix, window, cx)))
            })
            .children(item.checked.map(|is_checked| {
                Icon::new(IconName::Check)
                    .small()
                    .flex_none()
                    .text_color(cx.theme().primary)
                    .when(!is_checked, |icon| icon.invisible())
            }))
            .children(
                item.icon
                    .clone()
                    .map(|icon| icon.small().flex_none().text_color(muted)),
            )
            .child(div().flex_1().whitespace_nowrap().child(item.label.clone()))
            .when(item.leaves_app, |this| this.child(external_mark(cx)))
            .children(shortcut.map(|shortcut| div().pl_4().text_color(muted).child(shortcut)))
            .children(item.star.as_ref().map(|star| self.render_star(ix, star, cx)))
            .when(item.submenu.is_some(), |this| {
                this.child(Icon::new(IconName::ChevronRight).small().flex_none().text_color(muted))
            })
            .children(self.render_submenu(ix))
            .into_any_element()
    }
}

impl FluentBuilder for Menu {}

impl EventEmitter<DismissEvent> for Menu {}

impl EventEmitter<LeaveSubmenu> for Menu {}

impl Focusable for Menu {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Menu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let line = Tokens::of(cx).border_variant;
        let muted = cx.theme().muted_foreground;
        let mut entries: Vec<AnyElement> = self
            .entries
            .iter()
            .enumerate()
            .map(|(ix, entry)| match entry {
                Entry::Separator => div().flex_none().h_px().my_1p5().mx_neg_1().bg(line).into_any_element(),
                Entry::Heading(label) => h_flex()
                    .flex_none()
                    .h(HEADING_HEIGHT)
                    .px_1p5()
                    .text_xs()
                    .text_color(muted)
                    .child(div().max_w(HEADING_WIDTH).truncate().child(label.clone()))
                    .into_any_element(),
                Entry::Item(item) => self.render_item(ix, item, window, cx),
            })
            .collect();
        let footer = entries.split_off(self.footer_from.unwrap_or(entries.len()).min(entries.len()));
        let list = v_flex()
            .relative()
            .min_h_0()
            .child(
                v_flex()
                    .id("menu-entries")
                    .min_h_0()
                    .track_scroll(&self.scroll)
                    .overflow_y_scroll()
                    .children(entries),
            )
            .vertical_scrollbar(&self.scroll);
        v_flex()
            .id("menu")
            .max_h(window.viewport_size().height * TALLEST)
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::select_next))
            .on_action(cx.listener(Self::select_previous))
            .on_action(cx.listener(Self::confirm))
            .on_action(cx.listener(Self::step_in))
            .on_action(cx.listener(Self::step_out))
            .on_action(cx.listener(|this, _: &Cancel, window, cx| this.cancel(window, cx)))
            .on_hover(cx.listener(|this, is_hovered, _, _| this.hovered = *is_hovered))
            .on_mouse_down_out(cx.listener(|this, _, window, cx| {
                let inside_submenu = this
                    .open_submenu
                    .as_ref()
                    .is_some_and(|(_, submenu)| submenu.read(cx).hovered);
                if !inside_submenu && !this.nested {
                    this.close(window, cx);
                }
            }))
            .floating_surface(cx)
            .font_family(UI_FONT)
            .occlude()
            .min_w(MIN_WIDTH)
            .p_1()
            .text_sm()
            .child(list)
            .children(footer)
    }
}

#[derive(IntoElement)]
pub struct MenuButton {
    id: SharedString,
    trigger: Button,
    anchor: Anchor,
    builder: Builder,
}

impl MenuButton {
    pub fn new(
        id: impl Into<SharedString>,
        trigger: Button,
        anchor: Anchor,
        builder: impl Fn(Menu, &mut Window, &mut App) -> Menu + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            trigger,
            anchor,
            builder: Rc::new(builder),
        }
    }
}

#[derive(Default)]
struct OpenMenu {
    menu: Option<Entity<Menu>>,
}

impl OpenMenu {
    fn show(
        open: &Entity<Self>,
        builder: &Builder,
        window: &mut Window,
        cx: &mut Context<PopoverState>,
    ) -> Entity<Menu> {
        if let Some(menu) = &open.read(cx).menu {
            return menu.clone();
        }
        let built = builder(Menu::new(window.focused(cx), cx), window, cx);
        let menu = cx.new(|_| built);
        menu.focus_handle(cx).focus(window, cx);
        open.update(cx, |open, _| open.menu = Some(menu.clone()));
        let open = open.downgrade();
        cx.subscribe_in(
            &menu,
            window,
            move |popover, _, _: &DismissEvent, window, cx| {
                popover.dismiss(window, cx);
                let _ = open.update(cx, |open, _| open.menu = None);
            },
        )
        .detach();
        menu
    }
}

impl RenderOnce for MenuButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let open = window.use_keyed_state(self.id.clone(), cx, |_, _| OpenMenu::default());
        let builder = self.builder;
        Popover::new(SharedString::from(format!("{}-popover", self.id)))
            .appearance(false)
            .overlay_closable(false)
            .trigger(self.trigger)
            .anchor(self.anchor)
            .content(move |_, window, cx| OpenMenu::show(&open, &builder, window, cx))
    }
}
