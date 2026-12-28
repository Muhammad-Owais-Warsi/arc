use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme, Icon, Sizable, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::actions::arc::{OpenFolderVariables, OpenWorkspaceVariables, ReloadVariables};
use crate::fs::scope::{Found, Place};
use crate::fs::variable::Variable;
use crate::fs::variables::Target;
use crate::theme::MONO_FONT;
use crate::ui::IconName;

const CARD_WIDTH: Rems = rems(20.);
const SECRET_DOTS: &str = "••••••••";

pub struct VarCard {
    name: SharedString,
    value: Entity<InputState>,
    filled: Option<String>,
}

impl VarCard {
    pub fn new(name: SharedString, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let value = cx.new(|cx| InputState::new(window, cx).placeholder("Value"));
        cx.subscribe_in(&value, window, |this, _, event, window, cx| match event {
            InputEvent::PressEnter { .. } | InputEvent::Blur => this.save(window, cx),
            _ => {}
        })
        .detach();
        Self {
            name,
            value,
            filled: None,
        }
    }

    fn found(&self) -> Option<Found> {
        crate::fs::variables::current().get(&self.name).cloned()
    }

    fn typed(&self, cx: &App) -> String {
        self.value.read(cx).value().to_string()
    }

    fn fill(&mut self, found: Option<&Found>, window: &mut Window, cx: &mut Context<Self>) {
        let shown = found.map(|found| found.value.clone()).unwrap_or_default();
        let typing = self.value.read(cx).focus_handle(cx).is_focused(window);
        if typing || self.filled.as_ref() == Some(&shown) {
            return;
        }
        self.value.update(cx, |state, cx| state.set_value(shown.clone(), window, cx));
        self.filled = Some(shown);
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(found) = self.found() else {
            return;
        };
        let typed = self.typed(cx);
        if typed == found.value || found.secret {
            return;
        }
        if let Some(target) = crate::fs::variables::home_of(&self.name, &found) {
            self.keep(&target, &found.environment, window, cx);
        }
    }

    fn keep(&mut self, target: &Target, environment: &str, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.typed(cx);
        let variable = Variable {
            environment: environment.to_string(),
            ..Variable::new(self.name.to_string(), typed.clone())
        };
        if crate::fs::variables::copy_into(target, &variable).is_ok() {
            self.filled = Some(typed);
            window.dispatch_action(Box::new(ReloadVariables), cx);
            cx.notify();
        }
    }
}

impl Focusable for VarCard {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.value.focus_handle(cx)
    }
}

impl Render for VarCard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let found = self.found();
        self.fill(found.as_ref(), window, cx);
        let muted = cx.theme().muted_foreground;
        let header = h_flex()
            .justify_between()
            .gap_2()
            .child(div().font_family(MONO_FONT).text_xs().text_color(muted).truncate().child(self.name.clone()))
            .when_some(found.as_ref().filter(|found| !found.environment.is_empty()), |this, found| {
                this.child(environment_chip(&found.environment, cx))
            });
        let body = match &found {
            Some(found) => self.defined(found, cx),
            None => self.missing(cx),
        };
        v_flex()
            .w(CARD_WIDTH)
            .px_2p5()
            .py_2()
            .gap_2()
            .child(header)
            .children(body)
    }
}

impl VarCard {
    fn defined(&self, found: &Found, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let home = crate::fs::variables::home_of(&self.name, found);
        let editable = home.is_some() && !found.secret;
        let active = crate::fs::env::read_active();
        let mut rows = vec![self.value_row(found, editable, cx)];
        if let Some(target) = home.clone().filter(|_| editable && found.environment.is_empty() && !active.is_empty()) {
            rows.push(self.only_for(target, active, cx));
        }
        rows.push(source_row(found, home, cx));
        rows
    }

    fn value_row(&self, found: &Found, editable: bool, cx: &App) -> AnyElement {
        let theme = cx.theme();
        if editable {
            return Input::new(&self.value).small().font_family(MONO_FONT).into_any_element();
        }
        match (found.secret, found.value.is_empty()) {
            (_, true) => div().text_sm().italic().text_color(theme.muted_foreground).child("Empty"),
            (true, false) => h_flex()
                .gap_1p5()
                .text_sm()
                .child(Icon::new(IconName::Lock).xsmall().text_color(theme.muted_foreground))
                .child(div().font_family(MONO_FONT).child(SECRET_DOTS)),
            (false, false) => div()
                .font_family(MONO_FONT)
                .text_sm()
                .text_color(theme.foreground)
                .line_clamp(4)
                .child(found.value.clone()),
        }
        .into_any_element()
    }

    fn only_for(&self, target: Target, environment: String, cx: &mut Context<Self>) -> AnyElement {
        let label = format!("Only for {environment}");
        h_flex()
            .justify_between()
            .gap_2()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child("Used in all environments")
            .child(
                Button::new("only-for")
                    .xsmall()
                    .ghost()
                    .label(label)
                    .on_click(cx.listener(move |card, _, window, cx| card.keep(&target, &environment, window, cx))),
            )
            .into_any_element()
    }

    fn missing(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = cx.theme();
        let active = crate::fs::env::read_active();
        let headline = match active.is_empty() {
            true => "Not set".to_string(),
            false => format!("Not set for {active}"),
        };
        let places = crate::fs::variables::start_folder()
            .map(|start| crate::fs::variables::destinations(&start))
            .unwrap_or_else(|| vec![("Workspace".to_string(), Target::Workspace)]);
        let buttons = places.into_iter().enumerate().map(|(ix, (label, target))| {
            Button::new(("add-to", ix))
                .xsmall()
                .ghost()
                .icon(place_icon(&target))
                .label(label)
                .on_click(cx.listener(move |card, _, window, cx| card.keep(&target, "", window, cx)))
        });
        vec![
            div().text_sm().text_color(theme.danger).child(headline).into_any_element(),
            Input::new(&self.value).small().font_family(MONO_FONT).into_any_element(),
            h_flex()
                .flex_wrap()
                .gap_1()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(div().mr_1().child("Add to"))
                .children(buttons)
                .into_any_element(),
        ]
    }
}

fn source_row(found: &Found, home: Option<Target>, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let (icon, place) = match &found.place {
        Place::Request => (IconName::File, "This request".to_string()),
        Place::Folder(name) => (IconName::Folder, name.clone()),
        Place::Workspace => (IconName::BriefcaseBusiness, "Workspace".to_string()),
    };
    h_flex()
        .pt_1p5()
        .gap_1p5()
        .border_t_1()
        .border_color(theme.border)
        .text_xs()
        .text_color(theme.muted_foreground)
        .child(Icon::new(icon).xsmall())
        .child(div().flex_1().truncate().child(place.clone()))
        .when_some(home, |this, target| {
            this.child(
                Button::new("open-home")
                    .xsmall()
                    .ghost()
                    .label(format!("Open {place}"))
                    .on_click(move |_, window, cx| match &target {
                        Target::Folder(path) => {
                            window.dispatch_action(Box::new(OpenFolderVariables(path.to_string_lossy().into_owned())), cx)
                        }
                        Target::Workspace => window.dispatch_action(Box::new(OpenWorkspaceVariables), cx),
                    }),
            )
        })
        .into_any_element()
}

fn place_icon(target: &Target) -> IconName {
    match target {
        Target::Folder(_) => IconName::Folder,
        Target::Workspace => IconName::BriefcaseBusiness,
    }
}

fn environment_chip(environment: &str, cx: &App) -> AnyElement {
    let color = cx.theme().primary;
    div()
        .flex_none()
        .px_1p5()
        .rounded(px(super::var_token::TOKEN_RADIUS))
        .text_xs()
        .text_color(color)
        .bg(color.alpha(super::var_token::TOKEN_FILL))
        .child(environment.to_string())
        .into_any_element()
}
