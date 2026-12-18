use gpui_kit::component::input::InputToken;
use gpui_kit::component::text::TextView;
use gpui_kit::component::{ActiveTheme, Icon, Sizable, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::parts::{attachment_chip, code_text_size, icon_button, indented, muted_icon, tinted, working_dots};
use crate::agent::message::{Message, Piece};
use crate::agent::panel_model::AgentPanel;
use crate::agent::thread::{Entry, ToolCall};
use crate::agent::tool_label::{ToolKind, describe};
use crate::agent::wire::ToolStatus;
use crate::theme::UI_FONT;
use crate::ui::IconName;
use crate::ui::tokens::alpha;

const DETAIL_HEIGHT: Rems = rems(16.);
const PICTURE_HEIGHT: Rems = rems(8.);
const LABEL_SIZE: Rems = rems(0.8125);
const SHOW_SECONDS_AFTER: u64 = 10;

impl AgentPanel {
    pub(super) fn render_thread(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let entries: Vec<AnyElement> = (0..self.thread().entries.len())
            .map(|ix| self.render_entry(ix, cx))
            .collect();
        let approval = self
            .approval()
            .map(|approval| self.render_approval(approval, window, cx).into_any_element());
        v_flex()
            .id("agent-thread")
            .flex_1()
            .min_h_0()
            .pb_4()
            .overflow_y_scroll()
            .track_scroll(self.scroll())
            .on_scroll(cx.listener(|this, event: &ScrollEvent, window, cx| {
                let upwards = event.delta.pixel_delta(window.line_height()).y > px(0.);
                this.scrolled(upwards);
                cx.notify();
            }))
            .children(entries)
            .children(approval)
            .when(self.is_working(), |this| {
                this.child(self.render_progress(cx))
            })
            .when(self.is_loading(), |this| {
                this.child(
                    div()
                        .px_4()
                        .py_2()
                        .text_size(LABEL_SIZE)
                        .text_color(cx.theme().muted_foreground)
                        .child("Loading thread…"),
                )
            })
    }

    fn render_entry(&self, ix: usize, cx: &mut Context<Self>) -> AnyElement {
        let content = match &self.thread().entries[ix] {
            Entry::User(message) => self.render_user(ix, message, cx).into_any_element(),
            Entry::Message(text) => div()
                .px_4()
                .py_2()
                .text_sm()
                .font_family(UI_FONT)
                .child(TextView::markdown(("agent-message", ix), text.clone()).selectable(true))
                .into_any_element(),
            Entry::Thought(text) => self.render_thought(ix, text, cx).into_any_element(),
            Entry::Tool(call) => self.render_tool(ix, call, cx).into_any_element(),
            Entry::Failure(reason) => self.render_failure(reason, cx).into_any_element(),
        };
        div()
            .flex_none()
            .w_full()
            .child(content)
            .when(self.thread().ends_turn(ix), |this| {
                this.child(self.render_turn_controls(ix, cx))
            })
            .into_any_element()
    }

    fn render_user(&self, ix: usize, message: &Message, cx: &App) -> impl IntoElement {
        let lines: Vec<AnyElement> = message
            .lines()
            .into_iter()
            .enumerate()
            .map(|(row, pieces)| render_line(SharedString::from(format!("{ix}-{row}")), pieces, cx))
            .collect();
        let pictures: Vec<AnyElement> = message
            .mentions
            .iter()
            .filter_map(|mentioned| mentioned.attachment.picture())
            .enumerate()
            .map(|(nth, picture)| {
                img(picture.clone())
                    .id(SharedString::from(format!("agent-picture-{ix}-{nth}")))
                    .object_fit(ObjectFit::ScaleDown)
                    .max_w_full()
                    .max_h(PICTURE_HEIGHT)
                    .rounded_sm()
                    .into_any_element()
            })
            .collect();
        div().px_2().pt_2().pb_3().child(
            v_flex()
                .gap_2()
                .p_3()
                .rounded_md()
                .border_1()
                .border_color(cx.theme().border)
                .bg(cx.theme().background)
                .font_family(cx.theme().mono_font_family.clone())
                .text_size(code_text_size(cx))
                .child(v_flex().w_full().children(lines))
                .when(!pictures.is_empty(), |this| {
                    this.child(h_flex().flex_wrap().gap_2().children(pictures))
                }),
        )
    }

    fn render_turn_controls(&self, ix: usize, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let copy = if self.was_copied(ix) {
            tinted(IconName::Check, cx.theme().success)
        } else {
            tinted(IconName::Copy, muted)
        };
        let latest = ix + 1 == self.thread().entries.len();
        h_flex()
            .px_4()
            .py_1()
            .gap_1()
            .justify_end()
            .opacity(0.7)
            .hover(|this| this.opacity(1.))
            .child(
                icon_button(("agent-copy", ix), copy, "Copy This Agent Response", cx)
                    .on_click(cx.listener(move |this, _, _, cx| this.copy_reply(ix, cx))),
            )
            .child(
                icon_button(
                    ("agent-to-prompt", ix),
                    tinted(IconName::UserArrowUp, muted),
                    "Scroll to User Message",
                    cx,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(prompt) = this.thread().prompt_before(ix) {
                        this.scroll_to_entry(prompt, cx);
                    }
                })),
            )
            .when(latest, |this| {
                this.child(
                    icon_button("agent-to-top", tinted(IconName::ArrowUp, muted), "Scroll to Top", cx)
                        .on_click(cx.listener(|this, _, _, cx| this.scroll_to_top(cx))),
                )
            })
    }

    fn render_failure(&self, reason: &str, cx: &App) -> impl IntoElement {
        let danger = cx.theme().danger;
        div().px_4().py_2().child(
            h_flex()
                .items_start()
                .gap_2()
                .p_2()
                .rounded_md()
                .border_1()
                .border_color(alpha(danger, 0.4))
                .bg(alpha(danger, 0.08))
                .child(
                    Icon::new(IconName::CircleAlert)
                        .small()
                        .text_color(danger),
                )
                .child(div().flex_1().min_w_0().text_sm().child(reason.to_string())),
        )
    }

    fn render_row(
        &self,
        id: &'static str,
        ix: usize,
        icon: AnyElement,
        label: impl IntoElement,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let chevron = if self.is_expanded(ix) {
            IconName::ChevronUp
        } else {
            IconName::ChevronDown
        };
        let group = SharedString::from(format!("{id}-{ix}"));
        h_flex()
            .id((id, ix))
            .group(group.clone())
            .w_full()
            .gap_2()
            .cursor_pointer()
            .text_size(LABEL_SIZE)
            .text_color(cx.theme().muted_foreground)
            .child(icon)
            .child(div().flex_1().min_w_0().truncate().child(label))
            .child(
                div()
                    .flex_none()
                    .p_0p5()
                    .rounded_sm()
                    .hover(|this| this.bg(cx.theme().list_hover))
                    .invisible()
                    .group_hover(group, |this| this.visible())
                    .child(muted_icon(chevron, cx)),
            )
            .on_click(cx.listener(move |this, _, _, cx| this.toggle_expanded(ix, cx)))
    }

    fn render_thought(&self, ix: usize, text: &str, cx: &mut Context<Self>) -> impl IntoElement {
        let icon = muted_icon(IconName::Lightbulb, cx).into_any_element();
        v_flex()
            .px_4()
            .py_1()
            .gap_1p5()
            .child(self.render_row("agent-thought", ix, icon, "Thinking", cx))
            .when(self.is_expanded(ix), |this| {
                this.child(indented(cx).text_sm().font_family(UI_FONT).child(
                    TextView::markdown(("agent-thought-text", ix), text.to_string())
                        .selectable(true),
                ))
            })
    }

    fn render_tool(&self, ix: usize, call: &ToolCall, cx: &mut Context<Self>) -> impl IntoElement {
        let (kind, label) = describe(&call.title, call.input.as_ref());
        let icon = match call.status {
            ToolStatus::Pending | ToolStatus::Running => {
                working_dots(self.frame(), cx).into_any_element()
            }
            ToolStatus::Failed => Icon::new(IconName::CircleX)
                .small()
                .text_color(cx.theme().danger)
                .into_any_element(),
            ToolStatus::Canceled => muted_icon(IconName::Minus, cx).into_any_element(),
            ToolStatus::Completed => muted_icon(tool_icon(kind), cx).into_any_element(),
        };
        v_flex()
            .px_4()
            .py_1()
            .gap_1p5()
            .child(self.render_row("agent-tool", ix, icon, label, cx))
            .when(self.is_expanded(ix), |this| {
                this.child(self.render_tool_detail(ix, call, cx))
            })
    }

    fn render_tool_detail(&self, ix: usize, call: &ToolCall, cx: &App) -> impl IntoElement {
        let input = call
            .input
            .as_ref()
            .and_then(|input| serde_json::to_string_pretty(input).ok());
        let parts = [("Input", input), ("Output", call.output.clone())];
        indented(cx).gap_2().children(
            parts
                .into_iter()
                .filter_map(|(name, text)| text.map(|text| (name, text)))
                .map(|(name, text)| {
                    v_flex()
                        .gap_1()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(name)
                        .child(
                            div()
                                .id((SharedString::from(format!("agent-{name}")), ix))
                                .max_h(DETAIL_HEIGHT)
                                .overflow_y_scroll()
                                .font_family(cx.theme().mono_font_family.clone())
                                .child(text),
                        )
                }),
        )
    }

    fn render_progress(&self, cx: &App) -> impl IntoElement {
        let seconds = self.elapsed().as_secs();
        let label = if self.approval().is_some() {
            Some("Awaiting Confirmation…".to_string())
        } else {
            (seconds >= SHOW_SECONDS_AFTER).then(|| format!("{seconds}s"))
        };
        h_flex()
            .flex_none()
            .px_4()
            .py_2()
            .gap_2()
            .text_size(LABEL_SIZE)
            .text_color(cx.theme().muted_foreground)
            .child(working_dots(self.frame(), cx))
            .children(label)
    }
}

fn render_line(id: SharedString, pieces: Vec<Piece>, cx: &App) -> AnyElement {
    let plain = match pieces[..] {
        [] => Some(" "),
        [Piece::Text(text)] => Some(text),
        _ => None,
    };
    if let Some(text) = plain {
        return div().w_full().child(text.to_string()).into_any_element();
    }
    let mut shown: Vec<AnyElement> = Vec::new();
    for piece in pieces {
        match piece {
            Piece::Text(text) => shown.extend(
                text.split_inclusive(' ')
                    .map(|word| div().max_w_full().child(word.to_string()).into_any_element()),
            ),
            Piece::Mention(attachment) => {
                let id = SharedString::from(format!("agent-mention-{id}-{}", shown.len()));
                let chip = InputToken::label(attachment.name.clone()).max_w_full();
                shown.push(attachment_chip(id, chip, attachment.clone(), cx).into_any_element());
            }
        }
    }
    h_flex()
        .id(id)
        .w_full()
        .flex_wrap()
        .children(shown)
        .into_any_element()
}

fn tool_icon(kind: ToolKind) -> IconName {
    match kind {
        ToolKind::Look => IconName::Search,
        ToolKind::Open => IconName::File,
        ToolKind::Create => IconName::Plus,
        ToolKind::Edit => IconName::Pencil,
        ToolKind::Save => IconName::Check,
        ToolKind::Delete => IconName::Trash,
        ToolKind::Send => IconName::Send,
        ToolKind::Switch => IconName::Variable,
        ToolKind::Install => IconName::Download,
        ToolKind::Other => IconName::Hammer,
    }
}
