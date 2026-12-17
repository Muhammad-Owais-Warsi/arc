use gpui_kit::base::dock::{Panel, PanelEvent};
use gpui_kit::component::button::Button;
use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{ActiveTheme, Icon, Sizable, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::actions::arc::{
    CreateWorkspace, FinishSetup, OpenSettings, OpenSettingsFile, OpenWorkspace, SwitchWorkspace, ThemeChange, ToggleAgentPanel,
    ToggleThreads,
};
use super::setup::{SETUP_CONTEXT, SetupPage, divider};
use crate::dock::tabs::Playground;
use crate::file_panel::FilePanel;
use crate::fs::first_run;
use crate::tab_manager::actions::NewRequestTab;
use crate::toast::{ToastRoot, ToastVariant};
use crate::ui::{GhostButton, IconName};

const COLUMN_WIDTH: Rems = rems(32.);
const TAGLINE_TEXT: Rems = rems(0.7);
const LOGO_SIZE: Rems = rems(3.25);
const ROW_HEIGHT: Rems = rems(1.75);
const WORKSPACE_LIMIT: usize = 5;
const AGENT_PITCH: &str = "Connect an agent and watch it open, edit and send requests in your \
                           own tabs. It asks before saving, deleting, or sending anything that can \
                           change data.";

struct Entry {
    icon: IconName,
    label: SharedString,
    action: Box<dyn Action>,
}

impl Entry {
    fn new(icon: IconName, label: impl Into<SharedString>, action: impl Action) -> Self {
        Self {
            icon,
            label: label.into(),
            action: Box::new(action),
        }
    }
}

pub struct WelcomeScreen {
    focus: FocusHandle,
    workspaces: Vec<String>,
    setup: Option<SetupPage>,
}

impl WelcomeScreen {
    pub fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
            workspaces: Vec::new(),
            setup: None,
        }
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.workspaces = FilePanel::list_workspace_dirs()
            .into_iter()
            .map(|(name, _)| name)
            .take(WORKSPACE_LIMIT)
            .collect();
        let needs_setup = self.workspaces.is_empty() && !first_run::is_finished();
        self.setup = needs_setup.then(|| SetupPage::new(cx));
        cx.notify();
    }

    fn return_to_onboarding(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.setup = Some(SetupPage::new(cx));
        window.focus(&self.focus, cx);
        cx.notify();
    }

    fn finish_setup(&mut self, _: &FinishSetup, window: &mut Window, cx: &mut Context<Self>) {
        if self.setup.take().is_none() {
            return;
        }
        if let Err(err) = first_run::finish() {
            ToastRoot::show_detail(
                cx,
                ToastVariant::Error,
                "Could not save your setup".into(),
                err.to_string().into(),
            );
        }
        window.focus(&self.focus, cx);
        cx.notify();
    }

    fn step_focus(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "down" => window.focus_next(cx),
            "up" => window.focus_prev(cx),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    fn render_second_section(&self, window: &Window, cx: &App) -> impl IntoElement {
        if self.workspaces.is_empty() {
            let entries = vec![
                Entry::new(IconName::Settings, "Open Settings", OpenSettings),
                Entry::new(IconName::SlidersHorizontal, "Choose Theme", ThemeChange),
                Entry::new(IconName::Code, "Edit Settings File", OpenSettingsFile),
            ];
            return render_section("Configure", entries, window, cx);
        }
        let entries = self
            .workspaces
            .iter()
            .map(|name| Entry::new(IconName::Folder, name.clone(), SwitchWorkspace(name.clone())))
            .collect();
        render_section("Workspaces", entries, window, cx)
    }
}

pub(super) fn render_brand(cx: &App) -> Div {
    h_flex()
        .gap_4()
        .child(
            Icon::new(IconName::Arc)
                .size(LOGO_SIZE)
                .flex_none()
                .text_color(cx.theme().foreground),
        )
        .child(
            v_flex()
                .child(div().text_base().child("Welcome to Arc"))
                .child(
                    div()
                        .text_size(TAGLINE_TEXT)
                        .italic()
                        .text_color(cx.theme().muted_foreground)
                        .child("The API client your agent can drive"),
                ),
        )
}

fn render_section(title: &str, entries: Vec<Entry>, window: &Window, cx: &App) -> Div {
    v_flex()
        .w_full()
        .child(
            h_flex()
                .px_1()
                .mb_2()
                .gap_2()
                .child(
                    div()
                        .font_family(cx.theme().mono_font_family.clone())
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(title.to_uppercase()),
                )
                .child(div().flex_1().h_px().bg(cx.theme().border)),
        )
        .children(
            entries
                .into_iter()
                .map(|entry| render_entry(entry, window, cx)),
        )
}

fn render_entry(entry: Entry, window: &Window, cx: &App) -> impl IntoElement {
    let Entry {
        icon,
        label,
        action,
    } = entry;
    Button::new(label.clone())
        .ghost_on_panel(cx)
        .small()
        .w_full()
        .h(ROW_HEIGHT)
        .px_1()
        .child(
            h_flex()
                .w_full()
                .min_w_0()
                .gap_2()
                .text_sm()
                .child(
                    Icon::new(icon)
                        .small()
                        .text_color(cx.theme().muted_foreground),
                )
                .child(div().flex_1().min_w_0().truncate().child(label))
                .children(shortcut_for(action.as_ref(), window, cx)),
        )
        .on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx))
}

fn render_agent_card(window: &Window, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    v_flex()
        .w_full()
        .p_2()
        .gap_1()
        .rounded_md()
        .border_1()
        .border_color(theme.border)
        .bg(linear_gradient(
            0.,
            linear_color_stop(theme.sidebar, 1.),
            linear_color_stop(theme.background, 0.45),
        ))
        .child(
            h_flex()
                .gap_1p5()
                .text_sm()
                .child(
                    Icon::new(IconName::Sparkle)
                        .small()
                        .text_color(theme.muted_foreground),
                )
                .child("Work with an Agent"),
        )
        .child(
            div()
                .mb_2()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(AGENT_PITCH),
        )
        .child(
            Button::new("welcome-agent")
                .outline()
                .small()
                .w_full()
                .h(ROW_HEIGHT)
                .child(
                    h_flex()
                        .gap_2()
                        .text_sm()
                        .child("Open Agent Panel")
                        .children(shortcut_for(&ToggleAgentPanel, window, cx)),
                )
                .on_click(|_, window, cx| window.dispatch_action(Box::new(ToggleAgentPanel), cx)),
        )
}

fn shortcut_for(action: &dyn Action, window: &Window, cx: &App) -> Option<Div> {
    let shortcut = Kbd::global_binding_for_action(action, window)?;
    Some(
        div()
            .flex_none()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child(shortcut.appearance(false)),
    )
}

impl Panel for WelcomeScreen {
    fn panel_name(&self) -> &'static str {
        "welcome"
    }

    fn zoomable(&self, _cx: &App) -> bool {
        false
    }
}

impl EventEmitter<PanelEvent> for WelcomeScreen {}

impl Focusable for WelcomeScreen {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Playground for WelcomeScreen {
    fn tab_label(&self, _cx: &App) -> SharedString {
        match self.setup {
            Some(_) => "Onboarding".into(),
            None => "Welcome".into(),
        }
    }

    fn tab_prefix(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let logo = Icon::new(IconName::Arc).small();
        Some(logo.text_color(cx.theme().muted_foreground).into_any_element())
    }
}

impl WelcomeScreen {
    fn render_return(&self, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .w_full()
            .gap_4()
            .child(divider(cx))
            .child(
                Button::new("return-to-onboarding")
                    .ghost_on_panel(cx)
                    .small()
                    .w_full()
                    .h(ROW_HEIGHT)
                    .child(div().text_xs().child("Return to Onboarding"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.return_to_onboarding(window, cx);
                    })),
            )
    }

    fn render_start(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let workspace = if self.workspaces.is_empty() {
            Entry::new(IconName::FolderPlus, "Create Workspace", CreateWorkspace)
        } else {
            Entry::new(IconName::FolderOpen, "Open Workspace", OpenWorkspace)
        };
        let starters = vec![
            Entry::new(IconName::Plus, "New Request", NewRequestTab),
            workspace,
            Entry::new(IconName::Clock, "Browse Threads", ToggleThreads),
        ];
        v_flex()
            .w_full()
            .max_w(COLUMN_WIDTH)
            .p_8()
            .gap_6()
            .child(h_flex().w_full().justify_center().mb_4().child(render_brand(cx)))
            .child(render_section("Get Started", starters, window, cx))
            .child(self.render_second_section(window, cx))
            .child(render_agent_card(window, cx))
            .child(self.render_return(cx))
    }
}

impl Render for WelcomeScreen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = match &self.setup {
            Some(setup) => setup.render(window, cx),
            None => self.render_start(window, cx),
        };
        div()
            .size_full()
            .when(self.setup.is_some(), |this| this.key_context(SETUP_CONTEXT))
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::finish_setup))
            .on_key_down(cx.listener(Self::step_focus))
            .text_color(cx.theme().foreground)
            .overflow_y_scrollbar()
            .child(h_flex().min_h_full().justify_center().child(page))
    }
}
