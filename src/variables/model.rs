use std::collections::HashMap;
use std::path::PathBuf;

use gpui_kit::component::combobox::{ComboboxEvent, ComboboxState};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::searchable_list::SearchableVec;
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
pub(super) struct Value {
    pub environment: String,
    pub input: Entity<InputState>,
}

pub(super) type EnvironmentSelect = ComboboxState<SearchableVec<String>>;

#[derive(Clone)]
pub(super) struct Row {
    pub key: Entity<InputState>,
    pub values: Vec<Value>,
    pub select: Entity<EnvironmentSelect>,
    pub active: bool,
    pub secret: bool,
}

impl Row {
    pub fn value_for(&self, environment: &str) -> Option<&Value> {
        self.values.iter().find(|value| value.environment == environment)
    }

    pub fn shown(&self, environment: &str) -> Option<&Value> {
        self.value_for(environment).or_else(|| self.value_for(""))
    }

    pub fn environments(&self) -> Vec<String> {
        let mut names: Vec<String> = std::iter::once(String::new())
            .chain(fs::env::names())
            .filter(|name| self.value_for(name).is_some())
            .collect();
        let unknown: Vec<String> = self
            .values
            .iter()
            .map(|value| value.environment.clone())
            .filter(|name| !names.contains(name))
            .collect();
        names.extend(unknown);
        names
    }
}

pub struct Variables {
    rows: Vec<Row>,
    draft: Option<Draft>,
    parents: Option<PathBuf>,
    above: Option<(u64, HashMap<String, String>)>,
    at_workspace: bool,
    pub scroll: UniformListScrollHandle,
}

impl Variables {
    pub fn new() -> Self {
        Self {
            rows: Vec::new(),
            draft: None,
            parents: None,
            above: None,
            at_workspace: false,
            scroll: UniformListScrollHandle::new(),
        }
    }

    pub fn at_the_workspace() -> Self {
        Self {
            at_workspace: true,
            ..Self::new()
        }
    }

    pub fn at_workspace(&self) -> bool {
        self.at_workspace
    }

    pub fn set_parents(&mut self, start: Option<PathBuf>) {
        if self.parents != start {
            self.above = None;
        }
        self.parents = start;
    }

    pub(super) fn overrides(&mut self, name: &str) -> Option<String> {
        let start = self.parents.as_deref()?;
        let generation = fs::variable::generation();
        if self.above.as_ref().is_none_or(|(made, _)| *made != generation) {
            self.above = Some((generation, fs::variables::defined_above(start)));
        }
        self.above.as_ref().and_then(|(_, above)| above.get(name).cloned())
    }

    pub fn destinations(&self) -> Vec<(String, Target)> {
        self.parents
            .as_deref()
            .map(fs::variables::destinations)
            .unwrap_or_else(|| vec![("Workspace".to_string(), Target::Workspace)])
    }

    pub fn load(&mut self, variables: &[Variable], window: &mut Window, cx: &mut Context<Self>) {
        self.rows = fs::variable::grouped(variables)
            .iter()
            .map(|group| self.made_row(group, window, cx))
            .collect();
        cx.notify();
    }

    pub fn variables(&self, cx: &App) -> Vec<Variable> {
        self.rows.iter().flat_map(|row| variables_of(row, cx)).collect()
    }

    pub fn matches(&self, saved: &[Variable], cx: &App) -> bool {
        self.variables(cx) == fs::variable::flattened(saved)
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

    pub fn add_variable(&mut self, variable: Variable, window: &mut Window, cx: &mut Context<Self>) {
        let made = self.made_row(&[variable], window, cx);
        self.rows.push(made);
        self.changed(cx);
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

    pub fn set_environments(&mut self, ix: usize, shown: &[String], window: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.rows.get(ix) else {
            return;
        };
        let mut wanted: Vec<String> = shown.iter().map(|name| fs::variable::tag(name)).collect();
        if wanted.is_empty() {
            wanted.push(row.values.first().map(|value| value.environment.clone()).unwrap_or_default());
        }
        let missing: Vec<String> = wanted
            .iter()
            .filter(|name| row.value_for(name).is_none())
            .cloned()
            .collect();
        for name in missing {
            self.add_environment(ix, &name, window, cx);
        }
        self.rows[ix].values.retain(|value| wanted.contains(&value.environment));
        let labels: Vec<String> = self.rows[ix].environments().iter().map(|name| label_of(name)).collect();
        let select = self.rows[ix].select.clone();
        select.update(cx, |select, cx| select.set_selected_values(&labels, window, cx));
        self.changed(cx);
    }

    pub fn drop_environment(&mut self, ix: usize, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.rows.get(ix) else {
            return;
        };
        let kept: Vec<String> = row
            .environments()
            .into_iter()
            .filter(|kept| *kept != fs::variable::tag(name))
            .map(|kept| label_of(&kept))
            .collect();
        self.set_environments(ix, &kept, window, cx);
    }

    pub fn add_environment(&mut self, ix: usize, environment: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.rows.get(ix) else {
            return;
        };
        let start = row
            .shown(&fs::env::read_active())
            .or_else(|| row.values.first())
            .map(|value| value.input.read(cx).value().to_string())
            .unwrap_or_default();
        let secret = row.secret;
        let input = self.value_input(&start, secret, window, cx);
        self.rows[ix].values.push(Value {
            environment: fs::variable::tag(environment),
            input,
        });
        let labels: Vec<String> = self.rows[ix].environments().iter().map(|name| label_of(name)).collect();
        let select = self.rows[ix].select.clone();
        select.update(cx, |select, cx| select.set_selected_values(&labels, window, cx));
        self.changed(cx);
    }

    pub fn set_secret(&mut self, ix: usize, secret: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.rows.get_mut(ix) else {
            return;
        };
        row.secret = secret;
        let inputs: Vec<_> = row.values.iter().map(|value| value.input.clone()).collect();
        for input in inputs {
            input.update(cx, |state, cx| state.set_masked(secret, window, cx));
        }
        self.changed(cx);
    }

    pub fn take_secrets(&mut self, saved: &[Variable], window: &mut Window, cx: &mut Context<Self>) {
        let newly_secret: Vec<usize> = self
            .rows
            .iter()
            .enumerate()
            .filter(|(_, row)| !row.secret)
            .filter(|(_, row)| {
                let key = row.key.read(cx).value().trim().to_string();
                saved.iter().any(|variable| variable.secret && variable.key.trim() == key)
            })
            .map(|(ix, _)| ix)
            .collect();
        for ix in newly_secret {
            self.set_secret(ix, true, window, cx);
        }
    }

    pub fn copy_to_place(&mut self, ix: usize, name: &str, target: &Target, cx: &mut Context<Self>) {
        let Some(row) = self.rows.get(ix) else {
            return;
        };
        let variables = variables_of(row, cx);
        let key = variables.first().map(|variable| variable.key.clone()).unwrap_or_default();
        match variables.iter().try_for_each(|variable| fs::variables::copy_into(target, variable)) {
            Ok(()) => ToastRoot::show(cx, ToastVariant::Success, format!("Copied {key} to {name}").into()),
            Err(err) => ToastRoot::show_detail(
                cx,
                ToastVariant::Error,
                format!("Could not copy {key}").into(),
                err.to_string().into(),
            ),
        }
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        cx.emit(VariablesEvent::Changed);
        cx.notify();
    }

    fn made_row(&mut self, group: &[Variable], window: &mut Window, cx: &mut Context<Self>) -> Row {
        let first = group.first().cloned().unwrap_or_else(|| Variable::new("", ""));
        let key = cx.new(|cx| InputState::new(window, cx).default_value(first.key.clone()));
        self.watch(&key, window, cx);
        let values = group
            .iter()
            .map(|variable| Value {
                environment: variable.environment.clone(),
                input: self.value_input(&variable.value, first.secret, window, cx),
            })
            .collect::<Vec<Value>>();
        let shown: Vec<String> = group.iter().map(|variable| variable.environment.clone()).collect();
        let select = self.environment_select(&shown, window, cx);
        Row {
            key,
            values,
            select,
            active: first.active,
            secret: first.secret,
        }
    }

    fn environment_select(&mut self, chosen: &[String], window: &mut Window, cx: &mut Context<Self>) -> Entity<EnvironmentSelect> {
        let mut choices: Vec<String> = std::iter::once(String::new()).chain(fs::env::names()).collect();
        choices.extend(chosen.iter().filter(|name| !choices.contains(name)).cloned().collect::<Vec<_>>());
        let picked: Vec<gpui_kit::component::IndexPath> = choices
            .iter()
            .enumerate()
            .filter(|(_, name)| chosen.contains(name))
            .map(|(ix, _)| gpui_kit::component::IndexPath::new(ix))
            .collect();
        let labels: Vec<String> = choices.iter().map(|name| label_of(name)).collect();
        let select = cx.new(|cx| ComboboxState::new(SearchableVec::new(labels), picked, window, cx).multiple(true));
        cx.subscribe_in(&select, window, |this, select, event: &ComboboxEvent<SearchableVec<String>>, window, cx| {
            if let ComboboxEvent::Change(shown) = event {
                if let Some(ix) = this.rows.iter().position(|row| row.select == *select) {
                    this.set_environments(ix, shown, window, cx);
                }
            }
        })
        .detach();
        select
    }

    fn value_input(&mut self, text: &str, secret: bool, window: &mut Window, cx: &mut Context<Self>) -> Entity<InputState> {
        let text = text.to_string();
        let input = cx.new(|cx| InputState::new(window, cx).masked(secret).default_value(text));
        fs::env_tokens::sync_tokens(&input, window, cx);
        self.watch(&input, window, cx);
        input
    }

    fn watch(&mut self, input: &Entity<InputState>, window: &mut Window, cx: &mut Context<Self>) {
        cx.subscribe_in(input, window, |_, state, event, window, cx| {
            if matches!(event, InputEvent::Change) {
                fs::env_tokens::sync_tokens(state, window, cx);
                cx.emit(VariablesEvent::Changed);
            }
        })
        .detach();
    }
}

impl DraftTable for Variables {
    fn draft_slot(&mut self) -> &mut Option<Draft> {
        &mut self.draft
    }

    fn adopt(&mut self, key: Entity<InputState>, value: Entity<InputState>, window: &mut Window, cx: &mut Context<Self>) {
        self.watch(&key, window, cx);
        self.watch(&value, window, cx);
        let select = self.environment_select(&[String::new()], window, cx);
        self.rows.push(Row {
            key,
            select,
            values: vec![Value {
                environment: String::new(),
                input: value,
            }],
            active: true,
            secret: false,
        });
        self.changed(cx);
    }
}

fn variables_of(row: &Row, cx: &App) -> Vec<Variable> {
    let key = row.key.read(cx).value().to_string();
    row.values
        .iter()
        .map(|value| Variable {
            key: key.clone(),
            value: value.input.read(cx).value().to_string(),
            active: row.active,
            environment: value.environment.clone(),
            secret: row.secret,
        })
        .collect()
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
            .map(|variable| self.made_row(std::slice::from_ref(variable), window, cx))
            .collect();
        let replaced = usize::from(at < self.rows.len());
        self.rows.splice(at..at + replaced, made);
        self.changed(cx);
    }
}

pub(super) fn label_of(environment: &str) -> String {
    match environment {
        "" => fs::variable::ALL_ENVIRONMENTS.to_string(),
        name => name.to_string(),
    }
}
