use gpui_kit::base::dock::{Panel, PanelEvent};
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme, Disableable, Icon, Sizable, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::registry::{Listing, Source};
use super::store::{AgentStore, Catalogue, Setup, is_added};
use crate::actions::agent::UseAgent;
use crate::dock::tabs::Playground;
use crate::settings::{AgentServer, AppSettings};
use crate::ui::metrics::button;
use crate::ui::tokens::{Tokens, alpha};
use crate::ui::{GhostButton, IconName};

const TITLE: &str = "ACP Registry";
const LEARN_MORE: &str = "https://agentclientprotocol.com/get-started/registry";
const LINK_HINT_WIDTH: Rems = rems(24.);
const TINT: f32 = 0.1;
const CARD_SHADE: f32 = 0.5;
const LEARN_MORE_HEIGHT: Rems = rems(1.75);
const TINT_HOVER: f32 = 0.2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Filter {
    All,
    Installed,
    NotInstalled,
}

impl Filter {
    const ALL: [Self; 3] = [Self::All, Self::Installed, Self::NotInstalled];

    fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Installed => "Installed",
            Self::NotInstalled => "Not Installed",
        }
    }

    fn keeps(self, is_installed: bool) -> bool {
        match self {
            Self::All => true,
            Self::Installed => is_installed,
            Self::NotInstalled => !is_installed,
        }
    }
}

pub struct RegistryPage {
    store: Entity<AgentStore>,
    search: Entity<InputState>,
    filter: Filter,
}

impl RegistryPage {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let store = AgentStore::global(cx);
        store.update(cx, |store, cx| {
            store.recheck(cx);
            store.refresh_if_stale(cx);
        });
        cx.observe(&store, |_, _, cx| cx.notify()).detach();
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search agents…"));
        cx.subscribe(&search, |_, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        })
        .detach();
        Self {
            store,
            search,
            filter: Filter::All,
        }
    }

    fn render_heading(&self, cx: &App) -> impl IntoElement {
        h_flex()
            .justify_between()
            .child(div().text_xl().child(TITLE))
            .child(
                Button::new("registry-learn-more")
                    .outline()
                    .small()
                    .h(LEARN_MORE_HEIGHT)
                    .child(
                        h_flex().gap_1().child("Learn More").child(
                            Icon::new(IconName::ArrowUpRight)
                                .xsmall()
                                .text_color(cx.theme().muted_foreground),
                        ),
                    )
                    .on_click(|_, _, cx| cx.open_url(LEARN_MORE)),
            )
    }

    fn render_filters(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (border, primary) = (cx.theme().border, cx.theme().primary);
        let hovered = cx.theme().list_hover;
        h_flex()
            .flex_none()
            .items_stretch()
            .rounded_md()
            .border_1()
            .border_color(border)
            .overflow_hidden()
            .children(Filter::ALL.into_iter().enumerate().map(|(ix, filter)| {
                let is_chosen = self.filter == filter;
                h_flex()
                    .id(("registry-filter", ix))
                    .px_3()
                    .py_1()
                    .text_sm()
                    .cursor_pointer()
                    .when(ix > 0, |this| this.border_l_1().border_color(border))
                    .map(|this| match is_chosen {
                        true => this.bg(alpha(primary, TINT)).text_color(primary),
                        false => this.hover(|this| this.bg(hovered)),
                    })
                    .child(filter.label())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.filter = filter;
                        cx.notify();
                    }))
            }))
    }

    fn shown(&self, cx: &App) -> Vec<Listing> {
        let needle = self.search.read(cx).value();
        self.store
            .read(cx)
            .listings()
            .iter()
            .filter(|listing| self.filter.keeps(is_added(&listing.id, cx)))
            .filter(|listing| listing.matches(&needle))
            .cloned()
            .collect()
    }

    fn render_empty(&self, cx: &mut Context<Self>) -> AnyElement {
        let store = self.store.read(cx);
        let has_listings = !store.listings().is_empty();
        let failure = match store.catalogue() {
            Catalogue::Failed(reason) if !has_listings => Some(reason.clone()),
            _ => None,
        };
        let text = match (&failure, has_listings, self.filter) {
            (Some(_), ..) => "Couldn't load the registry. Check your connection and try again.",
            (None, false, _) => "Loading agents…",
            (None, true, Filter::Installed) => "No installed agents match",
            (None, true, _) => "No agents match",
        };
        v_flex()
            .items_center()
            .gap_3()
            .py_8()
            .text_sm()
            .text_color(cx.theme().muted_foreground)
            .child(text)
            .when_some(failure, |this, reason| {
                this.child(div().text_xs().child(reason)).child(
                    Button::new("registry-reload")
                        .outline()
                        .small()
                        .label("Try Again")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.store.update(cx, |store, cx| store.refresh(cx));
                        })),
                )
            })
            .into_any_element()
    }

    fn render_card(&self, listing: Listing, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let icon = self.store.read(cx).icon(&listing.id);
        let links = [
            (IconName::Github, "Visit Agent Repository", &listing.repository),
            (IconName::Link, "Visit Agent Website", &listing.website),
            (IconName::FileText, "View Agent License", &listing.license),
        ];
        let links: Vec<AnyElement> = links
            .into_iter()
            .enumerate()
            .filter_map(|(ix, (icon, label, link))| {
                let id = SharedString::from(format!("registry-link-{}-{ix}", listing.id));
                Some(link_button(id, icon, label, link.clone()?, cx))
            })
            .collect();
        let note = self.note(&listing, cx);
        let line = Tokens::of(cx).border_variant;
        v_flex()
            .w_full()
            .p_3()
            .when(note.is_none(), |this| this.pb_5())
            .gap_2()
            .rounded_md()
            .border_1()
            .border_color(line)
            .bg(alpha(cx.theme().sidebar, CARD_SHADE))
            .child(
                h_flex()
                    .gap_2()
                    .child(icon.size_4().flex_none().text_color(muted))
                    .child(div().min_w_0().truncate().child(listing.name.clone()))
                    .child(
                        div()
                            .flex_1()
                            .text_sm()
                            .text_color(muted)
                            .child(format!("v{}", listing.version)),
                    )
                    .child(self.render_action(&listing, cx)),
            )
            .child(
                h_flex()
                    .gap_2()
                    .text_xs()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(listing.description.clone()),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_color(muted)
                            .child(format!("ID: {}", listing.id)),
                    )
                    .children(links),
            )
            .when_some(note, |this, (note, color)| {
                this.child(div().text_xs().text_color(color).child(note))
            })
    }

    fn note(&self, listing: &Listing, cx: &App) -> Option<(String, Hsla)> {
        let muted = cx.theme().muted_foreground;
        let store = self.store.read(cx);
        if let Source::Unavailable(reason) = listing.source {
            return Some((reason.into(), muted));
        }
        if is_added(&listing.id, cx)
            && let Setup::Failed(reason) = store.setup(&listing.id, cx)
        {
            return Some((reason, cx.theme().danger));
        }
        store
            .is_local(&listing.id)
            .then(|| ("Arc uses the copy already on your computer".into(), muted))
    }

    fn render_action(&self, listing: &Listing, cx: &mut Context<Self>) -> AnyElement {
        let button = action_button(format!("registry-{}", listing.id));
        let id = listing.id.clone();
        let store = self.store.clone();
        let server = AppSettings::global(cx).agent_servers.get(&id);
        let is_custom = matches!(server, Some(AgentServer::Custom { .. }));
        let setup = server.map(|_| self.store.read(cx).setup(&id, cx));
        let button = match setup {
            _ if matches!(listing.source, Source::Unavailable(_)) => {
                button.outline().label("Unavailable").disabled(true)
            }
            _ if is_custom => button.outline().label("Installed").disabled(true),
            Some(Setup::Installing(_)) => button.outline().label("Installing…").disabled(true),
            Some(Setup::Ready) => button.outline().label("Remove").on_click(move |_, _, cx| {
                store.update(cx, |store, cx| store.remove(&id, cx));
            }),
            Some(Setup::Failed(_)) => {
                let (dropped, from) = (id.clone(), store.clone());
                let again = button
                    .outline()
                    .label("Try Again")
                    .on_click(move |_, _, cx| {
                        store.update(cx, |store, cx| store.install(&id, cx));
                    });
                let remove = action_button(format!("registry-drop-{dropped}"))
                    .outline()
                    .label("Remove")
                    .on_click(move |_, _, cx| {
                        from.update(cx, |store, cx| store.remove(&dropped, cx));
                    });
                return h_flex().gap_2().child(again).child(remove).into_any_element();
            }
            None | Some(Setup::Missing) => button
                .custom(install_look(cx))
                .bg(alpha(cx.theme().primary, TINT))
                .icon(Icon::new(IconName::Download).xsmall())
                .label("Install")
                .on_click(move |_, window, cx| {
                    store.update(cx, |store, cx| store.install(&id, cx));
                    window.dispatch_action(Box::new(UseAgent(id.clone())), cx);
                }),
        };
        button.into_any_element()
    }
}

fn action_button(id: String) -> Button {
    Button::new(SharedString::from(id))
        .small()
        .h(button::size())
        .px_1p5()
}

fn install_look(cx: &App) -> ButtonCustomVariant {
    let primary = cx.theme().primary;
    ButtonCustomVariant::new(cx)
        .foreground(cx.theme().foreground)
        .hover(alpha(primary, TINT_HOVER))
        .active(alpha(primary, TINT_HOVER))
}

fn link_button(
    id: SharedString,
    icon: IconName,
    label: &'static str,
    link: String,
    cx: &App,
) -> AnyElement {
    let shown = SharedString::from(link.clone());
    let mut button = Button::new(id)
        .ghost_on_panel(cx)
        .xsmall()
        .icon(Icon::new(icon))
        .accessibility_label(label)
        .on_click(move |_, _, cx| cx.open_url(&link));
    button.interactivity().tooltip(move |window, cx| {
        let shown = shown.clone();
        Tooltip::element(move |_, cx| {
            v_flex()
                .max_w(LINK_HINT_WIDTH)
                .child(div().text_sm().child(label))
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(shown.clone()),
                )
        })
        .px_2()
        .py_1()
        .build(window, cx)
    });
    button.into_any_element()
}

impl Panel for RegistryPage {
    fn panel_name(&self) -> &'static str {
        "agent-registry"
    }

    fn zoomable(&self, _: &App) -> bool {
        false
    }
}

impl EventEmitter<PanelEvent> for RegistryPage {}

impl Focusable for RegistryPage {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.search.focus_handle(cx)
    }
}

impl Playground for RegistryPage {
    fn tab_label(&self, _: &App) -> SharedString {
        TITLE.into()
    }
}

impl Render for RegistryPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shown = self.shown(cx);
        let content = if shown.is_empty() {
            self.render_empty(cx)
        } else {
            let cards: Vec<AnyElement> = shown
                .into_iter()
                .map(|listing| self.render_card(listing, cx).into_any_element())
                .collect();
            v_flex().p_4().gap_4().children(cards).into_any_element()
        };
        let search_icon = Icon::new(IconName::Search)
            .small()
            .text_color(cx.theme().muted_foreground);
        v_flex()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(
                v_flex()
                    .flex_none()
                    .p_4()
                    .gap_4()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(self.render_heading(cx))
                    .child(
                        h_flex()
                            .items_stretch()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(Input::new(&self.search).prefix(search_icon)),
                            )
                            .child(self.render_filters(cx)),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(div().size_full().overflow_y_scrollbar().child(content)),
            )
    }
}
