use std::path::PathBuf;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::*;

use crate::fs;
use crate::fs::variable::Variable;
use crate::fs::variables::Target;
use crate::toast::{ToastRoot, ToastVariant};
use crate::ui::draft_row::{Draft, DraftTable};

pub enum VariablesEvent {
    Changed,
}

impl EventEmitter<VariablesEvent> for Variables {}

#[derive(Clone)]
pub(super) struct Row {
    pub key: Entity<InputState>,
    pub value: Entity<InputState>,
    pub active: bool,
    pub environment: String,
    pub secret: bool,
}

pub struct Variables {
    rows: Vec<Row>,
    draft: Option<Draft>,
    parents: Option<PathBuf>,
    pub scroll: UniformListScrollHandle,
}

impl Variables {
    pub fn new() -> Self {
        Self {
            rows: Vec::new(),
            draft: None,
            parents: None,
            scroll: UniformListScrollHandle::new(),
        }
    }

    pub fn set_parents(&mut self, start: Option<PathBuf>) {
        self.parents = start;
    }

    pub fn destinations(&self) -> Vec<(String, Target)> {
        self.parents
            .as_deref()
            .map(fs::variables::destinations)
            .unwrap_or_else(|| vec![("Workspace".to_string(), Target::Workspace)])
    }

    pub fn load(&mut self, variables: &[Variable], window: &mut Window, cx: &mut Context<Self>) {
        self.rows = variables
            .iter()
            .map(|variable| self.made_row(variable, window, cx))
            .collect();
        cx.notify();
    }

    pub fn variables(&self, cx: &App) -> Vec<Variable> {
        self.rows.iter().map(|row| variable_of(row, cx)).collect()
    }

    pub fn matches(&self, saved: &[Variable], cx: &App) -> bool {
        self.rows.len() == saved.len()
            && self
                .rows
                .iter()
                .zip(saved)
                .all(|(row, kept)| variable_of(row, cx) == *kept)
    }

    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    pub(super) fn row(&self, ix: usize) -> Option<Row> {
        self.rows.get(ix).cloned()
    }

    pub fn add_row(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let key = cx.new(|cx| InputState::new(window, cx).placeholder("Name"));
        let value = cx.new(|cx| InputState::new(window, cx).placeholder("Value"));
        self.adopt(key, value, window, cx);
    }

    pub fn remove_row(&mut self, ix: usize, cx: &mut Context<Self>) {
        if ix < self.rows.len() {
            self.rows.remove(ix);
            self.changed(cx);
        }
    }

    pub fn set_active(&mut self, ix: usize, active: bool, cx: &mut Context<Self>) {
        if let Some(row) = self.rows.get_mut(ix) {
            row.active = active;
            self.changed(cx);
        }
    }

    pub fn set_environment(&mut self, ix: usize, environment: &str, cx: &mut Context<Self>) {
        if let Some(row) = self.rows.get_mut(ix) {
            row.environment = fs::variable::tag(environment);
            self.changed(cx);
        }
    }

    pub fn copy_to_environment(&mut self, ix: usize, environment: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.rows.get(ix) else {
            return;
        };
        let copy = Variable {
            environment: fs::variable::tag(environment),
            ..variable_of(row, cx)
        };
        let made = self.made_row(&copy, window, cx);
        self.rows.insert(ix + 1, made);
        self.changed(cx);
    }

    pub fn set_secret(&mut self, ix: usize, secret: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.rows.get_mut(ix) else {
            return;
        };
        row.secret = secret;
        let value = row.value.clone();
        value.update(cx, |state, cx| state.set_masked(secret, window, cx));
        self.changed(cx);
    }

    pub fn copy_to_place(&mut self, ix: usize, name: &str, target: &Target, cx: &mut Context<Self>) {
        let Some(row) = self.rows.get(ix) else {
            return;
        };
        let variable = variable_of(row, cx);
        match fs::variables::copy_into(target, &variable) {
            Ok(()) => ToastRoot::show(
                cx,
                ToastVariant::Success,
                format!("Copied {} to {name}", variable.key).into(),
            ),
            Err(err) => ToastRoot::show_detail(
                cx,
                ToastVariant::Error,
                format!("Could not copy {}", variable.key).into(),
                err.to_string().into(),
            ),
        }
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        cx.emit(VariablesEvent::Changed);
        cx.notify();
    }

    fn made_row(&mut self, variable: &Variable, window: &mut Window, cx: &mut Context<Self>) -> Row {
        let key = cx.new(|cx| InputState::new(window, cx).default_value(variable.key.clone()));
        let secret = variable.secret;
        let value = cx.new(|cx| {
            InputState::new(window, cx)
                .masked(secret)
                .default_value(variable.value.clone())
        });
        fs::env_tokens::sync_tokens(&value, window, cx);
        self.watch(&key, &value, window, cx);
        Row {
            key,
            value,
            active: variable.active,
            environment: variable.environment.clone(),
            secret,
        }
    }

    fn watch(&mut self, key: &Entity<InputState>, value: &Entity<InputState>, window: &mut Window, cx: &mut Context<Self>) {
        for input in [key, value] {
            cx.subscribe_in(input, window, |_, state, event, window, cx| {
                if matches!(event, InputEvent::Change) {
                    fs::env_tokens::sync_tokens(state, window, cx);
                    cx.emit(VariablesEvent::Changed);
                }
            })
            .detach();
        }
    }
}

impl DraftTable for Variables {
    fn draft_slot(&mut self) -> &mut Option<Draft> {
        &mut self.draft
    }

    fn adopt(&mut self, key: Entity<InputState>, value: Entity<InputState>, window: &mut Window, cx: &mut Context<Self>) {
        self.watch(&key, &value, window, cx);
        self.rows.push(Row {
            key,
            value,
            active: true,
            environment: String::new(),
            secret: false,
        });
        self.changed(cx);
    }
}

fn variable_of(row: &Row, cx: &App) -> Variable {
    Variable {
        key: row.key.read(cx).value().to_string(),
        value: row.value.read(cx).value().to_string(),
        active: row.active,
        environment: row.environment.clone(),
        secret: row.secret,
    }
}

impl crate::table_paste::FillRows for Variables {
    fn fill_rows(
        &mut self,
        at: usize,
        rows: Vec<crate::pasted_rows::PastedRow>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let pasted: Vec<Variable> = rows
            .into_iter()
            .map(|row| Variable {
                active: row.active,
                ..Variable::new(row.key, row.value)
            })
            .collect();
        let at = at.min(self.rows.len());
        let made: Vec<Row> = pasted
            .iter()
            .map(|variable| self.made_row(variable, window, cx))
            .collect();
        let replaced = usize::from(at < self.rows.len());
        self.rows.splice(at..at + replaced, made);
        self.changed(cx);
    }
}
