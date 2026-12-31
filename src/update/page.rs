use gpui_kit::base::dock::{Panel, PanelEvent};
use gpui_kit::component::button::Button;
use gpui_kit::component::progress::Progress;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{ActiveTheme, Icon, Sizable, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::feed::{Release, profile_link};
use super::updater::{Stage, Updater, feed_link};
use crate::actions::arc::RestartToUpdate;
use crate::dock::tabs::Playground;
use crate::ui::metrics::button;
use crate::ui::tokens::Tokens;
use crate::ui::{IconName, Spinner, TintedButton, filled};

const TITLE: &str = "What's New";
const COLUMN_WIDTH: Rems = rems(40.);
const PROGRESS_WIDTH: Rems = rems(10.);
const DATE_FORMAT: &str = "%-d %B %Y";

pub struct WhatsNewPage {
    updater: Entity<Updater>,
    focus: FocusHandle,
}

impl WhatsNewPage {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let updater = Updater::global(cx);
        cx.observe(&updater, |_, _, cx| cx.notify()).detach();
        updater.update(cx, |updater, cx| updater.read_notes(cx));
        Self {
            updater,
            focus: cx.focus_handle(),
        }
    }

    fn summary(&self, cx: &App) -> String {
        let updater = self.updater.read(cx);
        let current = updater.current();
        match updater.stage() {
            Stage::Available(update) => {
                format!("Arc {} is available. You have {current}.", update.version)
            }
            Stage::Downloading(update, _) => {
                format!("Arc {} is downloading. You have {current}.", update.version)
            }
            Stage::Ready(update) => {
                format!("Arc {} is ready to install. You have {current}.", update.version)
            }
            Stage::Installing(update) | Stage::Restarting(update) => {
                format!("Installing Arc {}.", update.version)
            }
            Stage::Resting | Stage::Checking | Stage::UpToDate | Stage::Failed(_) => {
                format!("You have Arc {current}.")
            }
        }
    }

    fn render_action(&self, cx: &mut Context<Self>) -> AnyElement {
        match self.updater.read(cx).stage() {
            Stage::Available(_) => page_button("whats-new-download")
                .tinted(cx)
                .icon(Icon::new(IconName::Download).xsmall())
                .label("Download Update")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.updater
                        .update(cx, |updater, cx| updater.fetch_available(cx));
                }))
                .into_any_element(),
            Stage::Installing(_) | Stage::Restarting(_) => Spinner::new().small().into_any_element(),
            Stage::Downloading(_, percent) => div()
                .flex_none()
                .w(PROGRESS_WIDTH)
                .child(
                    Progress::new("whats-new-progress")
                        .xsmall()
                        .accessibility_label("Download progress")
                        .value(*percent),
                )
                .into_any_element(),
            Stage::Ready(_) => page_button("whats-new-restart")
                .tinted(cx)
                .label("Restart to Update")
                .on_click(|_, window, cx| window.dispatch_action(Box::new(RestartToUpdate), cx))
                .into_any_element(),
            Stage::Resting | Stage::Checking | Stage::UpToDate | Stage::Failed(_) => filled(
                page_button("whats-new-check")
                    .label("Check for Updates")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.updater.update(cx, |updater, cx| updater.check_now(cx));
                    })),
                cx,
            )
            .into_any_element(),
        }
    }

    fn render_notes(&self, cx: &App) -> AnyElement {
        let updater = self.updater.read(cx);
        let Some(feed) = updater.feed() else {
            let text = match updater.stage() {
                Stage::Failed(reason) => reason.clone(),
                _ if feed_link().is_none() => {
                    "Release notes show up here in installed copies of Arc.".into()
                }
                _ => "Loading release notes…".into(),
            };
            return div()
                .py_8()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(text)
                .into_any_element();
        };
        let current = updater.current();
        let releases = feed.releases().iter().map(|release| {
            let mark = if release.version > current {
                Some(("New for you", cx.theme().primary))
            } else if release.version == current {
                Some(("Installed", cx.theme().muted_foreground))
            } else {
                None
            };
            render_release(release, mark, cx)
        });
        v_flex().children(releases).into_any_element()
    }
}

fn render_release(release: &Release, mark: Option<(&'static str, Hsla)>, cx: &App) -> Div {
    let muted = cx.theme().muted_foreground;
    let date = release.date.format(DATE_FORMAT).to_string();
    let notes = release.notes().map(|(heading, notes)| {
        v_flex()
            .gap_1()
            .child(div().text_sm().text_color(muted).child(heading))
            .children(notes.iter().map(|note| {
                h_flex()
                    .items_start()
                    .gap_2()
                    .child(div().flex_none().text_color(muted).child("•"))
                    .child(div().flex_1().min_w_0().child(note.clone()))
            }))
    });
    v_flex()
        .py_5()
        .gap_3()
        .border_b_1()
        .border_color(Tokens::of(cx).border_variant)
        .child(
            h_flex()
                .items_baseline()
                .gap_3()
                .child(div().text_lg().child(release.version.to_string()))
                .child(div().text_sm().text_color(muted).child(date))
                .when_some(mark, |this, (label, color)| {
                    this.child(div().text_sm().text_color(color).child(label))
                }),
        )
        .children(notes)
        .when(!release.thanks.is_empty(), |this| {
            this.child(render_thanks(&release.thanks, cx))
        })
}

fn render_thanks(people: &[String], cx: &App) -> Div {
    let theme = cx.theme();
    let (link, link_hover) = (theme.link, theme.link_hover);
    h_flex()
        .flex_wrap()
        .gap_x_1()
        .text_sm()
        .text_color(theme.muted_foreground)
        .child("Thanks to")
        .children(people.iter().enumerate().map(|(index, login)| {
            let profile = profile_link(login);
            let separator = if index + 1 < people.len() { "," } else { "" };
            div()
                .id(SharedString::from(format!("thanks-{login}")))
                .text_color(link)
                .cursor_pointer()
                .hover(move |name| name.text_color(link_hover))
                .on_click(move |_, _, cx| cx.open_url(&profile))
                .child(format!("@{login}{separator}"))
        }))
}

fn page_button(id: &'static str) -> Button {
    Button::new(id).small().h(button::size()).px_1p5()
}

fn column() -> Div {
    div().w_full().max_w(COLUMN_WIDTH).mx_auto().px_4()
}

impl Panel for WhatsNewPage {
    fn panel_name(&self) -> &'static str {
        "whats-new"
    }

    fn zoomable(&self, _: &App) -> bool {
        false
    }
}

impl EventEmitter<PanelEvent> for WhatsNewPage {}

impl Focusable for WhatsNewPage {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Playground for WhatsNewPage {
    fn tab_label(&self, _: &App) -> SharedString {
        TITLE.into()
    }
}

impl Render for WhatsNewPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let heading = v_flex().min_w_0().child(div().text_xl().child(TITLE)).child(
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(self.summary(cx)),
        );
        v_flex()
            .track_focus(&self.focus)
            .size_full()
            .font_family(cx.theme().font_family.clone())
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(
                div()
                    .flex_none()
                    .py_4()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(
                        column().child(
                            h_flex()
                                .justify_between()
                                .gap_4()
                                .child(heading)
                                .child(self.render_action(cx)),
                        ),
                    ),
            )
            .child(
                div().flex_1().min_h_0().child(
                    div()
                        .size_full()
                        .overflow_y_scrollbar()
                        .child(column().child(self.render_notes(cx))),
                ),
            )
    }
}
