use gpui_kit::base::dock::{Panel, PanelEvent};
use gpui_kit::*;

use crate::dock::tabs::Playground;
use crate::env::save_report;
use crate::fs;
use crate::variables::{Variables, VariablesEvent};

pub struct WorkspacePage {
    pub(super) variables: Entity<Variables>,
    focus: FocusHandle,
}

impl WorkspacePage {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let variables = cx.new(|_| Variables::at_the_workspace());
        variables.update(cx, |table, cx| table.load(&fs::env::workspace_variables(), window, cx));
        cx.subscribe_in(&variables, window, |page: &mut Self, _, event, window, cx| match event {
            VariablesEvent::Changed => page.save(window, cx),
        })
        .detach();
        Self {
            variables,
            focus: cx.focus_handle(),
        }
    }

    pub fn reload(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let saved = fs::env::workspace_variables();
        if !self.variables.read(cx).matches(&saved, cx) {
            self.variables.update(cx, |table, cx| table.load(&saved, window, cx));
        }
        cx.notify();
    }

    pub fn add_variable(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.variables.update(cx, |table, cx| table.add_row(window, cx));
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let variables = self.variables.read(cx).variables(cx);
        save_report::saved(fs::env::set_workspace_variables(&variables), cx);
        let saved = fs::env::workspace_variables();
        self.variables.update(cx, |table, cx| table.take_secrets(&saved, window, cx));
    }
}

impl Panel for WorkspacePage {
    fn panel_name(&self) -> &'static str {
        "workspace-variables"
    }

    fn zoomable(&self, _: &App) -> bool {
        false
    }
}

impl EventEmitter<PanelEvent> for WorkspacePage {}

impl Focusable for WorkspacePage {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Playground for WorkspacePage {
    fn tab_label(&self, _: &App) -> SharedString {
        "Workspace Variables".into()
    }
}
