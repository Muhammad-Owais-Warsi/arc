use gpui_kit::component::input::Escape;
use gpui_kit::component::{ActiveTheme, Sizable, h_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::PANEL_CONTEXT;
use super::parts::icon_button;
use crate::actions::agent::{NewThread, OpenAgentRegistry};
use crate::agent::panel_model::AgentPanel;
use crate::agent::setup::Errand;
use crate::agent::store::{Setup, default_agent};
use crate::ui::{IconName, MenuButton, MenuItem};
use crate::ui::metrics::{button, tab};
use crate::ui::tokens::Tokens;

const HEADER: &str = "agent-header";

impl AgentPanel {
    pub(super) fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = Tokens::of(cx);
        let title = self.title();
        let untitled = title.is_none();
        let can_rename = !untitled && self.current_thread().is_some() && self.title_edit().is_none();
        let title = title.unwrap_or_else(|| match self.setup() {
            Setup::Unchosen => self.agent().name.to_string(),
            _ => format!("New {} Thread", self.agent().name),
        });
        let zoomed = self.is_zoomed();
        h_flex()
            .group(HEADER)
            .flex_none()
            .min_h(tab::height())
            .pl_2()
            .pr_1()
            .gap_2()
            .bg(tokens.tab_bar_background)
            .border_b_1()
            .border_color(tokens.border)
            .child(
                self.agent()
                    .icon
                    .clone()
                    .small()
                    .text_color(cx.theme().muted_foreground),
            )
            .child(match self.title_edit() {
                Some(edit) => edit
                    .field()
                    .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                        cx.stop_propagation();
                        this.abandon_title(window, cx);
                    })),
                None => div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .when(untitled, |this| this.text_color(cx.theme().muted_foreground))
                    .child(title),
            })
            .child(
                h_flex()
                    .flex_none()
                    .gap(button::spacing())
                    .when(can_rename, |this| {
                        this.child(
                            div().opacity(0.).group_hover(HEADER, |this| this.opacity(1.)).child(
                                icon_button(
                                    "agent-edit-title",
                                    IconName::Pencil,
                                    "Edit Thread Title",
                                    cx,
                                )
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.edit_title(window, cx);
                                })),
                            ),
                        )
                    })
                    .child(self.render_agent_menu(cx))
                    .child(
                        icon_button(
                            "agent-zoom",
                            if zoomed { IconName::Shrink } else { IconName::Expand },
                            if zoomed { "Zoom Out" } else { "Zoom In" },
                            cx,
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_zoom(cx))),
                    )
                    .child(self.render_thread_menu(cx)),
            )
    }

    fn render_agent_menu(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let focus = self.composer().focus_handle(cx);
        let panel = cx.weak_entity();
        let (store, current) = (self.store.clone(), self.agent().id.clone());
        MenuButton::new(
            "agent-new-thread-menu",
            icon_button("agent-new-thread", IconName::Plus, "New Thread…", cx),
            Anchor::TopRight,
            move |menu, _, cx| {
                let agents = store.read(cx).added(cx);
                let default = default_agent(cx);
                let next = default.clone().unwrap_or_else(|| current.to_string());
                let has_agents = !agents.is_empty();
                let add_label = if has_agents { "Add More Agents" } else { "Add Agent" };
                let menu = menu
                    .returning_to(focus.clone())
                    .shortcuts_in(PANEL_CONTEXT)
                    .when(has_agents, |menu| menu.heading("Agents"));
                agents
                    .into_iter()
                    .fold(menu, |menu, agent| {
                        let is_default = default.as_deref() == Some(agent.id.as_ref());
                        let starred = agent.id.to_string();
                        let starring = panel.clone();
                        let item = if agent.id.as_ref() == next {
                            MenuItem::action(agent.name, Box::new(NewThread))
                        } else {
                            let panel = panel.clone();
                            MenuItem::new(agent.name, move |window, cx| {
                                let _ = panel.update(cx, |panel, cx| {
                                    panel.use_agent(&agent.id, window, cx);
                                });
                            })
                        };
                        menu.item(item.icon(agent.icon).star(is_default, move |is_starred, window, cx| {
                            let default = is_starred.then(|| starred.clone());
                            let _ = starring.update(cx, |panel, cx| {
                                panel.set_default_agent(default, window, cx);
                            });
                        }))
                    })
                    .when(has_agents, |menu| menu.separator())
                    .item(
                        MenuItem::action(add_label, Box::new(OpenAgentRegistry))
                            .icon(IconName::Plus),
                    )
            },
        )
    }

    fn render_thread_menu(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let panel = cx.weak_entity();
        let blank = self.thread().is_empty();
        let sign_ins = self.sign_ins(cx);
        let disconnects = self.disconnects(cx);
        let can_sign_in = self.can_sign_in();
        let can_sign_out = self.can_sign_out();
        let account = self.account().map(|account| account.lines.clone()).unwrap_or_default();
        let has_account = !account.is_empty() || can_sign_out || !sign_ins.is_empty() || !disconnects.is_empty();
        let agent = self.agent().name.clone();
        MenuButton::new(
            "agent-thread-options",
            icon_button("agent-thread-menu", IconName::Ellipsis, "Thread Options", cx),
            Anchor::TopRight,
            move |menu, _, _| {
                let (copy, scroll) = (panel.clone(), panel.clone());
                let copy = MenuItem::new("Copy Thread as Markdown", move |_, cx| {
                    let Some(panel) = copy.upgrade() else {
                        return;
                    };
                    let text = panel.read(cx).thread().as_markdown();
                    cx.write_to_clipboard(ClipboardItem::new_string(text));
                });
                let scroll = MenuItem::new("Scroll to Top", move |_, cx| {
                    let _ = scroll.update(cx, |panel, cx| panel.scroll_to_top(cx));
                });
                let menu = menu
                    .item(copy.disabled(blank))
                    .item(scroll.disabled(blank))
                    .when(has_account, |menu| menu.separator());
                let menu = account.iter().cloned().fold(menu, |menu, line| menu.heading(line));
                let errands = sign_ins
                    .iter()
                    .map(|login| (Errand::SignIn, login))
                    .chain(disconnects.iter().map(|login| (Errand::Disconnect, login)));
                let menu = errands.fold(menu, |menu, (errand, login)| {
                    let (panel, chosen) = (panel.clone(), login.clone());
                    let item = MenuItem::new(login.name.clone(), move |window, cx| {
                        let _ = panel.update(cx, |panel, cx| panel.run_errand(errand, &chosen, window, cx));
                    });
                    menu.item(item.disabled(!can_sign_in))
                });
                let (leaving, name) = (panel.clone(), agent.clone());
                menu.when(can_sign_out, |menu| {
                    let item = MenuItem::new(format!("Sign Out of {agent}"), move |window, cx| {
                        confirm_sign_out(leaving.clone(), &name, window, cx);
                    });
                    menu.item(item.disabled(!can_sign_in))
                })
            },
        )
    }
}

fn confirm_sign_out(panel: WeakEntity<AgentPanel>, agent: &str, window: &mut Window, cx: &mut App) {
    crate::ui::confirm(
        window,
        cx,
        format!("Sign out of {agent}?"),
        format!("This signs you out of {agent} on this computer, not only in Arc."),
        "Sign Out",
        move |_, cx| {
            let _ = panel.update(cx, |panel, cx| panel.sign_out(cx));
        },
    );
}
