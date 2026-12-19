use std::rc::Rc;

use gpui_kit::base::actions::{Cancel, Confirm, SelectDown, SelectUp};
use gpui_kit::component::button::Button;
use gpui_kit::component::popover::{Popover, PopoverState};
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
}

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

    pub fn shortcut(mut self, action: Box<dyn Action>) -> Self {
        self.shortcut = Some(action);
        self
    }

    pub fn link(label: impl Into<SharedString>, url: &'static str) -> Self {
        let mut item = Self::new(label, move |_, cx| cx.open_url(url));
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
}

impl Menu {
    pub fn new(returns_to: Option<FocusHandle>, cx: &mut App) -> Self {
        Self {
            entries: Vec::new(),
            selected: None,
            focus: cx.focus_handle(),
            returns_to,
            shortcut_context: None,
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
        self.selected = next;
        cx.notify();
    }

    fn select_previous(&mut self, _: &SelectUp, _: &mut Window, cx: &mut Context<Self>) {
        let before = self.selected;
        let previous = self
            .choosable()
            .rfind(|ix| before.is_none_or(|before| *ix < before))
            .or_else(|| self.choosable().next_back());
        self.selected = previous;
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
        let handler = item.handler.clone();
        self.close(window, cx);
        window.defer(cx, move |window, cx| handler(window, cx));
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
            .when(self.selected == Some(ix), |this| this.bg(cx.theme().accent))
            .when(item.is_disabled, |this| this.text_color(muted))
            .when(!item.is_disabled, |this| {
                this.on_hover(cx.listener(move |this, is_hovered, _, cx| {
                    if *is_hovered {
                        this.selected = Some(ix);
                    } else if this.selected == Some(ix) {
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
            .into_any_element()
    }
}

impl FluentBuilder for Menu {}

impl EventEmitter<DismissEvent> for Menu {}

impl Focusable for Menu {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Menu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let line = Tokens::of(cx).border_variant;
        let muted = cx.theme().muted_foreground;
        let entries: Vec<AnyElement> = self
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
        v_flex()
            .id("menu")
            .max_h(window.viewport_size().height * TALLEST)
            .overflow_y_scroll()
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::select_next))
            .on_action(cx.listener(Self::select_previous))
            .on_action(cx.listener(Self::confirm))
            .on_action(cx.listener(|this, _: &Cancel, window, cx| this.close(window, cx)))
            .on_mouse_down_out(cx.listener(|this, _, window, cx| this.close(window, cx)))
            .floating_surface(cx)
            .font_family(UI_FONT)
            .occlude()
            .min_w(MIN_WIDTH)
            .p_1()
            .text_sm()
            .children(entries)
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
