use crate::ui::{GhostButton, MenuButton, MenuItem};
use gpui_kit::component::button::Button;
use gpui_kit::component::hover_card::HoverCard;
use gpui_kit::component::input::{
    Enter, Escape, IndentInline, InlineTokenContext, InputToken, MoveDown, MoveUp, Textarea,
};
use gpui_kit::component::list::List;
use gpui_kit::component::popover::Popover;
use gpui_kit::component::progress::ProgressCircle;
use gpui_kit::component::{ActiveTheme, Icon, Selectable, Sizable, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::parts::{
    attachment_chip, attachment_icon, code_text_size, icon_button, muted_icon, plain_chip, tinted,
};
use crate::agent::composing::{Place, Suggestion, Suggestions};
use crate::agent::panel_model::AgentPanel;
use crate::agent::picker::MODEL_OPTION;
use crate::agent::wire::{ConfigOption, Usage};
use crate::ui::IconName;
use crate::ui::tokens::{Tokens, alpha};

const PRIVACY: &str = "What the agent reads, including responses, goes to your model provider. Variable values stay hidden.";
const WORKSPACE_LABEL: &str = "Requests & Folders";
const PICKER_WIDTH: Rems = rems(20.);
const PICKER_HEIGHT: Rems = rems(24.);
const PICKER_LABEL_WIDTH: Rems = rems(11.);
const PICKER_LABEL_SIZE: Rems = rems(0.75);
const SUGGESTIONS_WIDTH: Rems = rems(18.);
const SUGGESTIONS_HEIGHT: Rems = rems(18.);
const ROOMY_PICKERS: usize = 2;
const EXPANDED_HEIGHT: f32 = 0.8;

fn short_count(count: u64) -> String {
    if count < 1000 {
        count.to_string()
    } else {
        format!("{}k", count / 1000)
    }
}

impl AgentPanel {
    pub(super) fn render_composer(&self, blank: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let expanded = self.is_composer_expanded();
        let tall = blank || expanded;
        let (tokens, pasting) = (cx.weak_entity(), cx.weak_entity());
        let drop_target = Tokens::of(cx).drop_target_background;
        v_flex()
            .relative()
            .key_context("AgentComposer")
            .capture_action(Self::steer(
                |this, _: &Enter, selected, window, cx| {
                    this.accept_suggestion(selected, window, cx);
                },
                cx,
            ))
            .capture_action(Self::steer(
                |this, _: &IndentInline, selected, window, cx| {
                    this.accept_suggestion(selected, window, cx);
                },
                cx,
            ))
            .capture_action(Self::steer(
                |this, _: &MoveUp, _, _, cx| this.step_suggestion(-1, cx),
                cx,
            ))
            .capture_action(Self::steer(
                |this, _: &MoveDown, _, _, cx| this.step_suggestion(1, cx),
                cx,
            ))
            .capture_action(Self::steer(
                |this, _: &Escape, _, _, cx| this.dismiss_suggestions(cx),
                cx,
            ))
            .drag_over::<ExternalPaths>(move |this, _, _, _| this.bg(drop_target))
            .on_drop(cx.listener(|this, dropped: &ExternalPaths, window, cx| {
                this.attach_paths(dropped.paths(), window, cx);
            }))
            .map(|this| match (blank, expanded) {
                (true, _) => this.flex_1().min_h_0(),
                (false, true) => this.flex_none().h(relative(EXPANDED_HEIGHT)).border_t_1(),
                (false, false) => this.flex_none().border_t_1(),
            })
            .border_color(cx.theme().border)
            .bg(cx.theme().background)
            .p_2()
            .gap_2()
            .children(
                self.suggestions()
                    .map(|open| self.render_suggestions(open, blank, cx)),
            )
            .child(
                h_flex()
                    .items_start()
                    .when(tall, |this| this.flex_1().min_h_0())
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .when(tall, |this| this.h_full())
                            .font_family(cx.theme().mono_font_family.clone())
                            .child(
                                Textarea::new(self.composer())
                                    .appearance(false)
                                    .bordered(false)
                                    .small()
                                    .token(move |token, _, cx| render_token(&tokens, token, cx))
                                    .on_paste(move |item, window, cx| {
                                        pasting
                                            .update(cx, |panel, cx| panel.paste(item, window, cx))
                                            .unwrap_or(false)
                                    })
                                    .text_size(code_text_size(cx))
                                    .when(tall, |this| this.h(relative(1.))),
                            ),
                    )
                    .when(!blank, |this| {
                        this.child(self.render_composer_toggle(expanded, cx))
                    }),
            )
            .when(blank, |this| {
                this.child(
                    div()
                        .flex_none()
                        .px_1()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(PRIVACY),
                )
            })
            .child(self.render_toolbar(cx))
    }

    fn render_composer_toggle(&self, expanded: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let (icon, tooltip) = if expanded {
            (IconName::Shrink, "Minimize Message Editor")
        } else {
            (IconName::Expand, "Expand Message Editor")
        };
        let icon = tinted(icon, cx.theme().muted_foreground);
        icon_button("agent-expand-composer", icon, tooltip, cx)
            .on_click(cx.listener(|this, _, window, cx| this.toggle_composer(window, cx)))
    }

    fn render_toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let options: Vec<&ConfigOption> = self
            .thread()
            .config
            .iter()
            .filter(|option| option.choices.len() > 1)
            .rev()
            .collect();
        let (shown, folded): (Vec<_>, Vec<_>) =
            options.into_iter().partition(|option| option.is_main());
        let crowded = shown.len() + folded.len() > ROOMY_PICKERS;
        let pickers: Vec<AnyElement> = shown
            .into_iter()
            .map(|option| self.render_picker(option, crowded, cx))
            .collect();
        let folded = (!folded.is_empty()).then(|| self.render_folded_options(folded, cx));
        let usage = self
            .thread()
            .usage
            .as_ref()
            .map(|usage| render_usage(usage, cx));
        h_flex()
            .flex_none()
            .items_end()
            .gap_1()
            .child(
                h_flex()
                    .flex_none()
                    .gap_1()
                    .child(self.render_context_menu(cx))
                    .child(self.render_follow(cx)),
            )
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .gap_1()
                    .justify_end()
                    .children(usage.map(|usage| div().flex_none().child(usage)))
                    .children(folded.map(|folded| div().flex_none().child(folded)))
                    .children(pickers),
            )
            .child(div().flex_none().child(self.render_send(cx)))
    }

    fn render_context_menu(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let panel = cx.weak_entity();
        let icon = tinted(IconName::Plus, cx.theme().muted_foreground);
        MenuButton::new(
            "agent-context-menu",
            icon_button("agent-add-context", icon, "Add Context", cx),
            Anchor::BottomLeft,
            move |menu, _, _| {
                let browse = |label: &'static str, icon: IconName, place: Place| {
                    let panel = panel.clone();
                    MenuItem::new(label, move |window, cx| {
                        let _ = panel.update(cx, |panel, cx| panel.browse(place, window, cx));
                    })
                    .icon(icon)
                };
                let mentioning = panel.clone();
                let mention = MenuItem::new(WORKSPACE_LABEL, move |window, _| {
                    let panel = mentioning.clone();
                    window.on_next_frame(move |window, cx| {
                        let _ = panel.update(cx, |panel, cx| panel.begin_mention(window, cx));
                    });
                });
                menu.heading("Context")
                    .item(mention.icon(IconName::FolderTree))
                    .separator()
                    .heading("From Your Computer")
                    .item(browse("Files…", IconName::File, Place::Files))
                    .item(browse("Folder…", IconName::Folder, Place::Folders))
                    .item(browse("Image…", IconName::Image, Place::Images))
            },
        )
    }

    fn render_follow(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let follow = self.will_follow();
        let name = &self.agent().name;
        let (color, tooltip) = if follow {
            (cx.theme().primary, format!("Stop Following {name}"))
        } else {
            (cx.theme().muted_foreground, format!("Follow {name}"))
        };
        icon_button("agent-follow", tinted(IconName::Crosshair, color), tooltip, cx)
            .toggled(follow)
            .on_click(cx.listener(|this, _, window, cx| this.toggle_follow(window, cx)))
    }

    fn render_send(&self, cx: &mut Context<Self>) -> Button {
        let empty = self.composer().read(cx).value().trim().is_empty();
        if self.is_working() && empty {
            let danger = cx.theme().danger;
            let icon = tinted(IconName::StopFilled, danger);
            return icon_button("agent-stop", icon, "Stop Generation", cx)
                .bg(alpha(danger, 0.12))
                .on_click(cx.listener(|this, _, _, cx| this.stop(cx)));
        }
        let tooltip = match (empty, self.is_working()) {
            (true, _) => "Type to Send",
            (false, true) => "Queue Message",
            (false, false) => "Send",
        };
        let color = if empty {
            cx.theme().muted_foreground
        } else {
            cx.theme().primary
        };
        icon_button("agent-send", tinted(IconName::Send, color), tooltip, cx)
            .bg(cx.theme().secondary)
            .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
    }

    fn render_folded_options(
        &self,
        options: Vec<&ConfigOption>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let current: Vec<String> = options
            .iter()
            .map(|option| format!("{}: {}", option.name, option.current_name()))
            .collect();
        let icon = tinted(IconName::SlidersHorizontal, cx.theme().muted_foreground);
        let options: Vec<ConfigOption> = options.into_iter().cloned().collect();
        let panel = cx.weak_entity();
        MenuButton::new(
            "agent-folded-options",
            icon_button("agent-more-options", icon, current.join(", "), cx),
            Anchor::BottomLeft,
            move |menu, _, _| {
                options.iter().enumerate().fold(menu, |menu, (ix, option)| {
                    let menu = if ix > 0 { menu.separator() } else { menu };
                    let menu = menu.heading(option.name.clone());
                    option.choices.iter().fold(menu, |menu, choice| {
                        let (panel, id) = (panel.clone(), option.id.clone());
                        let value = choice.value.clone();
                        let item = MenuItem::new(choice.name.clone(), move |_, cx| {
                            let _ = panel.update(cx, |panel, cx| {
                                panel.choose(id.clone(), value.clone(), cx);
                            });
                        });
                        menu.item(item.checked(choice.value == option.current))
                    })
                })
            },
        )
    }

    fn render_picker(
        &self,
        option: &ConfigOption,
        crowded: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let name = option.current_name();
        let label = match name.rsplit_once('/') {
            Some((_, short)) if crowded => short,
            _ => name,
        };
        let trigger_style = StyleRefinement::default().flex().min_w_0();
        let trigger_style = if option.id == MODEL_OPTION {
            trigger_style.flex_shrink_1()
        } else {
            trigger_style.flex_shrink_0()
        };
        let list = self
            .picker()
            .filter(|picker| picker.option == option.id)
            .map(|picker| picker.list.clone());
        let is_open = list.is_some();
        let (color, chevron) = if is_open {
            (cx.theme().primary, IconName::ChevronUp)
        } else {
            (cx.theme().muted_foreground, IconName::ChevronDown)
        };
        let trigger = Button::new(SharedString::from(format!("agent-pick-{}", option.id)))
            .ghost_on_panel(cx)
            .small()
            .selected(is_open)
            .flex_shrink_1()
            .min_w_0()
            .overflow_hidden()
            .px_1()
            .child(
                h_flex()
                    .min_w_0()
                    .gap_1()
                    .text_size(PICKER_LABEL_SIZE)
                    .text_color(color)
                    .children(option.title().map(|title| {
                        div()
                            .flex_none()
                            .max_w(PICKER_LABEL_WIDTH)
                            .truncate()
                            .child(format!("{title}:"))
                    }))
                    .child(
                        div()
                            .min_w_0()
                            .when(option.title().is_some(), |this| {
                                this.text_color(cx.theme().foreground)
                            })
                            .max_w(PICKER_LABEL_WIDTH)
                            .truncate()
                            .child(label.to_string()),
                    )
                    .child(Icon::new(chevron).xsmall().flex_none()),
            )
            .tooltip(option.name.clone());
        let panel = cx.weak_entity();
        let id = option.id.clone();
        Popover::new(SharedString::from(format!("agent-picker-{}", option.id)))
            .anchor(Anchor::BottomRight)
            .trigger(trigger)
            .trigger_style(trigger_style)
            .open(is_open)
            .p_0()
            .on_open_change(move |open, window, cx| {
                let _ = panel.update(cx, |panel, cx| {
                    if *open {
                        panel.open_picker(&id, window, cx);
                    } else {
                        panel.close_picker(window, cx);
                    }
                });
            })
            .content(move |_, _, _| {
                div()
                    .w(PICKER_WIDTH)
                    .children(list.as_ref().map(|list| {
                        List::new(list)
                            .search_placeholder("Select an option…")
                            .max_h(PICKER_HEIGHT)
                            .p_1()
                    }))
            })
            .into_any_element()
    }

    fn render_suggestions(
        &self,
        open: &Suggestions,
        below: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tokens = Tokens::of(cx);
        let wide = matches!(open.items.first(), Some(Suggestion::Command { .. }));
        let rows: Vec<AnyElement> = (0..open.items.len())
            .map(|ix| self.render_suggestion(open, ix, cx))
            .collect();
        deferred(
            v_flex()
                .id("agent-suggestions")
                .occlude()
                .absolute()
                .left_2()
                .map(|this| if wide { this.right_2() } else { this.w(SUGGESTIONS_WIDTH) })
                .map(|this| {
                    if below {
                        this.top(rems(2.))
                    } else {
                        this.bottom_full().mb_1()
                    }
                })
                .max_h(SUGGESTIONS_HEIGHT)
                .overflow_y_scroll()
                .track_scroll(&open.scroll)
                .p_1()
                .rounded_md()
                .border_1()
                .border_color(tokens.border)
                .bg(tokens.elevated_surface_background)
                .shadow_md()
                .font_family(cx.theme().mono_font_family.clone())
                .text_size(code_text_size(cx))
                .children(rows),
        )
        .into_any_element()
    }

    fn render_suggestion(
        &self,
        open: &Suggestions,
        ix: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tokens = Tokens::of(cx);
        let item = &open.items[ix];
        let (icon, label, detail) = match item {
            Suggestion::Recent(attachment) => {
                (Some(IconName::History), attachment.location.clone(), None)
            }
            Suggestion::Saved(attachment) => (
                Some(attachment_icon(attachment)),
                attachment.location.clone(),
                None,
            ),
            Suggestion::Workspace => (Some(IconName::FolderTree), WORKSPACE_LABEL.into(), None),
            Suggestion::Browse(Place::Files) => {
                (Some(IconName::File), "Files from Computer…".into(), None)
            }
            Suggestion::Browse(Place::Folders) => {
                (Some(IconName::Folder), "Folder from Computer…".into(), None)
            }
            Suggestion::Browse(Place::Images) => (Some(IconName::Image), "Image…".into(), None),
            Suggestion::Command { name, description } => {
                (None, name.clone(), Some(description.clone()))
            }
        };
        let starts_section = ix > 0 && matches!(item, Suggestion::Workspace);
        div()
            .flex_none()
            .when(starts_section, |this| {
                this.mt_1().pt_1().border_t_1().border_color(tokens.border)
            })
            .child(
                h_flex()
                    .id(("agent-suggestion", ix))
                    .px_2()
                    .py_0p5()
                    .gap_2()
                    .rounded_sm()
                    .hover(|this| this.bg(tokens.ghost_element_hover))
                    .when(ix == open.selected, |this| this.bg(tokens.element_selected))
                    .children(icon.map(|icon| muted_icon(icon, cx).xsmall()))
                    .child(div().min_w_0().truncate().child(label))
                    .children(detail.map(|detail| {
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_color(tokens.text_muted)
                            .child(detail)
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            window.prevent_default();
                            this.accept_suggestion(ix, window, cx);
                        }),
                    ),
            )
            .into_any_element()
    }

    fn steer<A: Action>(
        pressed: impl Fn(&mut Self, &A, usize, &mut Window, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> impl Fn(&A, &mut Window, &mut App) + 'static {
        cx.listener(move |this, action: &A, window, cx| {
            let Some(selected) = this.suggestions().map(|open| open.selected) else {
                return;
            };
            cx.stop_propagation();
            pressed(this, action, selected, window, cx);
        })
    }
}

fn render_token(
    panel: &WeakEntity<AgentPanel>,
    token: &InlineTokenContext,
    cx: &App,
) -> AnyElement {
    let panel = panel.upgrade();
    let attachment = panel
        .as_ref()
        .and_then(|panel| panel.read(cx).attachment(token.token().id()))
        .cloned();
    let chip = InputToken::new(token);
    match attachment {
        Some(attachment) => {
            let id = ("agent-attachment", token.range().start);
            attachment_chip(id, chip, attachment, cx).into_any_element()
        }
        None => plain_chip(chip, cx).into_any_element(),
    }
}

fn render_usage(usage: &Usage, cx: &App) -> AnyElement {
    let percent = usage.percent();
    let used = short_count(usage.used);
    let size = short_count(usage.size);
    let cost = usage
        .cost
        .as_ref()
        .map(|cost| format!("{:.2} {}", cost.amount, cost.currency));
    HoverCard::new("agent-usage")
        .anchor(Anchor::BottomCenter)
        .trigger(
            div().p_1().child(
                ProgressCircle::new("agent-usage-ring")
                    .small()
                    .color(cx.theme().muted_foreground)
                    .value(percent),
            ),
        )
        .content(move |_, _, cx| {
            let muted = cx.theme().muted_foreground;
            let faint = |text: SharedString| div().text_color(muted).child(text);
            v_flex()
                .text_sm()
                .gap_1()
                .min_w(rems(9.))
                .child(faint("Context".into()))
                .child(
                    h_flex()
                        .gap_1()
                        .child(format!("{percent:.0}%"))
                        .child(faint("•".into()))
                        .child(used.clone())
                        .child(faint(format!("/ {size}").into())),
                )
                .children(cost.clone().map(|cost| {
                    v_flex()
                        .gap_1()
                        .pt_1()
                        .border_t_1()
                        .border_color(cx.theme().border)
                        .child(faint("Cost".into()))
                        .child(cost)
                }))
        })
        .into_any_element()
}
