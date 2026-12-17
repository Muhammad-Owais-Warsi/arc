use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{ActiveTheme, Disableable, Icon, Sizable, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::parts::{hint, install_progress, tinted};
use crate::actions::agent::OpenAgentRegistry;
use crate::agent::login::{Login, Means, as_text};
use crate::agent::setup::Errand;
use crate::agent::panel_model::AgentPanel;
use crate::agent::progress::Stage;
use crate::agent::setup::{Problem, Trouble};
use crate::agent::store::Setup;
use crate::agent::terminal;
use crate::ui::IconName;
use crate::ui::tokens::{Tokens, alpha};

const SCREEN_WIDTH: Rems = rems(18.);
const PROGRESS_WIDTH: Rems = rems(15.);
const LOGO_SIZE: Rems = rems(2.);
const REASON_HEIGHT: Rems = rems(10.);
const TINT: f32 = 0.08;

impl AgentPanel {
    pub(super) fn render_setup(&self, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let name = self.agent().name.clone();
        let content = match self.setup() {
            Setup::Ready => return Empty.into_any_element(),
            Setup::Unchosen => v_flex()
                .items_center()
                .gap_3()
                .child(self.agent().icon.clone().size(LOGO_SIZE).text_color(muted))
                .child(div().text_sm().child("No agent installed"))
                .child(
                    div()
                        .text_xs()
                        .text_center()
                        .text_color(muted)
                        .child("Install one to build, send and debug requests by chatting."),
                )
                .child(browse_button().primary())
                .into_any_element(),
            Setup::Installing(installing) => v_flex()
                .items_center()
                .gap_3()
                .w(PROGRESS_WIDTH)
                .child(self.agent().icon.clone().size(LOGO_SIZE).text_color(muted))
                .child(
                    v_flex()
                        .items_center()
                        .child(div().text_sm().text_center().child(format!("Installing {name}")))
                        .child(
                            div()
                                .text_xs()
                                .text_color(muted)
                                .child(format!("Version {}", installing.version)),
                        ),
                )
                .child(install_progress("agent-install-progress", installing.stage, cx))
                .child(
                    Button::new("agent-install-cancel")
                        .outline()
                        .small()
                        .label("Cancel")
                        .disabled(installing.stage == Stage::Stopping)
                        .on_click(cx.listener(|this, _, _, cx| this.cancel_install(cx))),
                )
                .into_any_element(),
            Setup::Missing => v_flex()
                .items_center()
                .gap_3()
                .child(self.agent().icon.clone().size(LOGO_SIZE).text_color(muted))
                .child(div().text_sm().child(format!("{name} isn't installed")))
                .child(
                    h_flex()
                        .gap_2()
                        .child(
                            Button::new("agent-install")
                                .primary()
                                .small()
                                .icon(Icon::new(IconName::Download))
                                .label("Install")
                                .on_click(cx.listener(|this, _, _, cx| this.install_agent(cx))),
                        )
                        .child(browse_button().outline()),
                )
                .into_any_element(),
            Setup::Failed(reason) => v_flex()
                .items_center()
                .gap_3()
                .child(tinted(IconName::CircleAlert, cx.theme().danger).size(LOGO_SIZE))
                .child(div().text_sm().child(format!("Couldn't install {name}")))
                .child(reason_text(reason, cx))
                .child(
                    h_flex()
                        .gap_2()
                        .child(
                            Button::new("agent-install-again")
                                .primary()
                                .small()
                                .label("Try Again")
                                .on_click(cx.listener(|this, _, _, cx| this.install_agent(cx))),
                        )
                        .child(copy_button(reason.clone())),
                )
                .into_any_element(),
        };
        v_flex()
            .flex_1()
            .min_h_0()
            .items_center()
            .justify_center()
            .p_4()
            .child(v_flex().items_center().max_w(SCREEN_WIDTH).child(content))
            .into_any_element()
    }

    pub(super) fn render_trouble(
        &self,
        trouble: &Trouble,
        blank: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        divided(self.trouble_callout(trouble, cx), blank)
    }

    fn trouble_callout(&self, trouble: &Trouble, cx: &mut Context<Self>) -> Div {
        let name = self.agent().name.clone();
        let danger = cx.theme().danger;
        let primary = cx.theme().primary;
        match &trouble.problem {
            Problem::Waiting(errand) => callout(
                IconName::Info,
                primary,
                errand.title(&name),
                cx,
            )
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child("Finish in the window or browser page that opened."),
            )
            .child(
                h_flex().child(
                    Button::new("agent-login-cancel")
                        .outline()
                        .small()
                        .label("Cancel")
                        .on_click(cx.listener(|this, _, _, cx| this.cancel_login(cx))),
                ),
            ),
            Problem::LoggedOut(reason) => {
                let logins: Vec<AnyElement> = self
                    .logins()
                    .iter()
                    .enumerate()
                    .map(|(ix, login)| self.render_login(ix, login, cx))
                    .collect();
                callout(IconName::Info, primary, format!("Sign in to {name}"), cx)
                    .child(reason_text(reason, cx))
                    .child(
                        h_flex()
                            .flex_wrap()
                            .gap_2()
                            .children(logins)
                            .child(self.render_retry(cx)),
                    )
            }
            Problem::Failed(reason) => {
                let title = if trouble.reload.is_some() {
                    "Couldn't open this thread".to_string()
                } else {
                    format!("Couldn't start {name}")
                };
                callout(IconName::CircleAlert, danger, title, cx)
                    .child(reason_text(reason, cx))
                    .child(
                        h_flex()
                            .gap_2()
                            .child(self.render_retry(cx))
                            .child(copy_button(reason.clone())),
                    )
            }
        }
    }

    pub(super) fn render_unattended(&self, setting: &str, blank: bool, cx: &App) -> Div {
        let name = &self.agent().name;
        let title = format!("{name} won't ask before it acts");
        let warning = callout(IconName::CircleAlert, cx.theme().warning, title, cx).child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(format!(
                    "“{setting}” lets it run commands and change files on its own. \
                     Arc still asks before saving, deleting or sending risky requests."
                )),
        );
        divided(warning, blank)
    }

    fn render_login(&self, ix: usize, login: &Login, cx: &mut Context<Self>) -> AnyElement {
        let command = self.login_launch(login, cx).map(|launch| as_text(&launch));
        let is_protocol = login.means == Means::Protocol;
        if !is_protocol && !terminal::CAN_OPEN && command.is_some() {
            let chosen = login.clone();
            return Button::new(("agent-login", ix))
                .outline()
                .small()
                .icon(Icon::new(IconName::Copy))
                .label(format!("Copy Command: {}", login.name))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.run_errand(Errand::SignIn, &chosen, window, cx);
                }))
                .into_any_element();
        }
        let is_possible = is_protocol || command.is_some();
        let detail = command
            .map(|command| format!("Runs “{command}” in a new window"))
            .or_else(|| login.description.clone());
        let chosen = login.clone();
        let button = Button::new(("agent-login", ix))
            .small()
            .label(login.name.clone())
            .disabled(!is_possible)
            .map(|this| if ix == 0 { this.primary() } else { this.outline() })
            .on_click(cx.listener(move |this, _, window, cx| this.log_in(&chosen, window, cx)));
        div()
            .id(("agent-login-hint", ix))
            .child(button)
            .when_some(detail, |this, detail| {
                this.tooltip(move |window, cx| hint(detail.clone()).build(window, cx))
            })
            .into_any_element()
    }

    fn render_retry(&self, cx: &mut Context<Self>) -> impl IntoElement {
        Button::new("agent-retry")
            .outline()
            .small()
            .label("Try Again")
            .on_click(cx.listener(|this, _, window, cx| this.retry(window, cx)))
    }
}

fn browse_button() -> Button {
    Button::new("agent-browse")
        .small()
        .label("Browse Agents")
        .on_click(|_, window, cx| window.dispatch_action(Box::new(OpenAgentRegistry), cx))
}

fn copy_button(reason: String) -> impl IntoElement {
    Button::new("agent-copy-reason")
        .outline()
        .small()
        .label("Copy Error")
        .on_click(move |_, _, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(reason.clone()));
        })
}

fn reason_text(reason: &str, cx: &App) -> impl IntoElement {
    div()
        .id("agent-reason")
        .w_full()
        .max_h(REASON_HEIGHT)
        .overflow_y_scroll()
        .text_xs()
        .text_color(cx.theme().muted_foreground)
        .child(reason.to_string())
}

fn divided(callout: Div, blank: bool) -> Div {
    if blank {
        callout.border_b_1()
    } else {
        callout.border_t_1()
    }
}

fn callout(icon: IconName, color: Hsla, title: String, cx: &App) -> Div {
    let tokens = Tokens::of(cx);
    v_flex()
        .flex_none()
        .gap_2()
        .p_2()
        .border_color(tokens.border)
        .bg(alpha(color, TINT))
        .child(
            h_flex()
                .gap_2()
                .child(tinted(icon, color).small())
                .child(div().text_sm().child(title)),
        )
}
