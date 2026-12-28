use crate::dock::tabs::Playground;
use crate::fs;
use crate::fs::request::KeyValue;

use super::save_report;
use crate::ui::method_tag;
use gpui_kit::base::dock::{Panel, PanelEvent};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::*;

use crate::ui::draft_row::{Draft, DraftTable};

pub enum EnvPlaygroundEvent {
    Renamed { old_name: String, new_name: String },
    Saved,
}

impl EventEmitter<EnvPlaygroundEvent> for EnvPlayground {}

#[derive(Clone)]
struct EnvRow {
    key: Entity<InputState>,
    value: Entity<InputState>,
    active: bool,
}

pub struct EnvPlayground {
    name: Entity<InputState>,
    initial_name: String,
    is_editing: bool,
    rows: Vec<EnvRow>,
    draft: Option<Draft>,
    adding: bool,
    dirty: bool,
    initial: Vec<KeyValue>,
    focus: FocusHandle,
    pub scroll: UniformListScrollHandle,
}

impl EnvPlayground {
    pub fn new(name: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let variables = Self::read_env_from_disk(&name);

        let initial_name = name.clone();
        let name = cx.new(|cx| InputState::new(window, cx).default_value(name));
        let rows = variables
            .iter()
            .map(|kv| {
                let key = cx.new(|cx| InputState::new(window, cx).default_value(&kv.key));
                let value = cx.new(|cx| InputState::new(window, cx).default_value(&kv.value));
                EnvRow {
                    key,
                    value,
                    active: kv.active,
                }
            })
            .collect();

        let initial = variables.clone();

        let mut this = Self {
            name,
            is_editing: false,
            rows,
            draft: None,
            adding: false,
            dirty: false,
            initial_name,
            initial,
            focus: cx.focus_handle(),
            scroll: UniformListScrollHandle::new(),
        };

        this.watch_all_inputs(window, cx);
        this
    }

    pub fn name(&self, cx: &App) -> String {
        self.name.read(cx).value().to_string()
    }

    pub fn name_input(&self) -> Entity<InputState> {
        self.name.clone()
    }

    pub fn editing(&self) -> bool {
        self.is_editing
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    pub fn row_input(&self, ix: usize) -> Option<(Entity<InputState>, Entity<InputState>, bool)> {
        self.rows.get(ix).map(|row| (row.key.clone(), row.value.clone(), row.active))
    }

    pub fn add_variable(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.adding = true;
        let draft = crate::ui::draft_row::draft(self, window, cx);
        draft.key.update(cx, |input, cx| input.focus(window, cx));
        cx.notify();
    }

    pub fn shows_table(&self) -> bool {
        self.adding || !self.rows.is_empty()
    }
}

impl DraftTable for EnvPlayground {
    fn draft_slot(&mut self) -> &mut Option<Draft> {
        &mut self.draft
    }

    fn adopt(&mut self, key: Entity<InputState>, value: Entity<InputState>, window: &mut Window, cx: &mut Context<Self>) {
        self.watch_row(key.clone(), value.clone(), window, cx);
        self.rows.push(EnvRow {
            key,
            value,
            active: true,
        });
        self.evaluate_dirty(cx);
        cx.notify();
    }
}

impl EnvPlayground {
    pub fn remove_variable(&mut self, ix: usize, cx: &mut Context<Self>) {
        if ix < self.rows.len() {
            self.rows.remove(ix);
            self.evaluate_dirty(cx);
            cx.notify();
        }
    }

    pub fn set_variable_active(&mut self, ix: usize, active: bool, cx: &mut Context<Self>) {
        if let Some(row) = self.rows.get(ix) {
            self.rows[ix] = EnvRow {
                key: row.key.clone(),
                value: row.value.clone(),
                active,
            };
            self.evaluate_dirty(cx);
            cx.notify();
        }
    }

    pub fn commit_name(&mut self, cx: &mut Context<Self>) {
        let new_name = self.name.read(cx).value().trim().to_string();
        if self.is_shared() || fs::env::is_all(&new_name) || new_name.is_empty() {
            crate::toast::ToastRoot::show(
                cx,
                crate::toast::ToastVariant::Error,
                "Pick another name. “All” means every environment.".into(),
            );
            return;
        }
        if new_name != self.initial_name {
            let result = fs::variables::rename(&self.initial_name, &new_name);
            if !save_report::saved(result, cx) {
                return;
            }
            let old_name = std::mem::replace(&mut self.initial_name, new_name.clone());
            cx.emit(EnvPlaygroundEvent::Renamed {
                old_name,
                new_name,
            });
        }
        self.is_editing = false;
        cx.notify();
    }

    fn read_env_from_disk(name: &str) -> Vec<KeyValue> {
        fs::env::read_rows(name)
    }

    pub fn is_shared(&self) -> bool {
        fs::env::is_all(&self.initial_name)
    }

    fn watch_all_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let watched: Vec<(Entity<InputState>, Entity<InputState>)> = self
            .rows
            .iter()
            .map(|row| (row.key.clone(), row.value.clone()))
            .collect();
        for (key, value) in watched {
            self.watch_row(key, value, window, cx);
        }
    }

    fn pasted_row(
        &mut self,
        pasted: &crate::pasted_rows::PastedRow,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> EnvRow {
        let key = cx.new(|cx| InputState::new(window, cx).default_value(pasted.key.clone()));
        let value = cx.new(|cx| InputState::new(window, cx).default_value(pasted.value.clone()));
        self.watch_row(key.clone(), value.clone(), window, cx);
        EnvRow {
            key,
            value,
            active: pasted.active,
        }
    }

    fn watch_row(
        &mut self,
        key: Entity<InputState>,
        value: Entity<InputState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.subscribe_in(&key, window, |this, _, event, _window, cx| {
            if matches!(event, InputEvent::Change) {
                this.evaluate_dirty(cx);
            }
        })
        .detach();
        cx.subscribe_in(&value, window, |this, _, event, _window, cx| {
            if matches!(event, InputEvent::Change) {
                this.evaluate_dirty(cx);
            }
        })
        .detach();
    }

    fn evaluate_dirty(&mut self, cx: &mut Context<Self>) {
        let dirty = !self.matches_initial(cx);
        if self.dirty != dirty {
            self.dirty = dirty;
            cx.notify();
        }
    }

    fn matches_initial(&self, cx: &App) -> bool {
        self.rows.len() == self.initial.len()
            && self.rows.iter().zip(&self.initial).all(|(row, saved)| {
                row.active == saved.active
                    && row.key.read(cx).value().as_ref() == saved.key
                    && row.value.read(cx).value().as_ref() == saved.value
            })
    }

    fn current_content(&self, cx: &mut Context<Self>) -> Vec<KeyValue> {
        self.rows
            .iter()
            .map(|row| KeyValue {
                key: row.key.read(cx).value().to_string(),
                value: row.value.read(cx).value().to_string(),
                active: row.active,
            })
            .collect()
    }

    pub fn save(&mut self, cx: &mut Context<Self>) {
        let variables = self.current_content(cx);
        let result = fs::env::set_variables(&self.initial_name, variables.clone());
        if !save_report::saved(result, cx) {
            return;
        }

        self.initial = variables;
        self.dirty = false;
        cx.emit(EnvPlaygroundEvent::Saved);
        cx.notify();
    }

    pub fn enable_editing(&mut self, cx: &mut Context<Self>) {
        self.is_editing = true;
        cx.notify();
    }

    pub fn disable_editing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.name.update(cx, |input, cx| {
            input.set_value(self.initial_name.clone(), window, cx);
        });
        self.is_editing = false;
        cx.notify();
    }
}

impl Panel for EnvPlayground {
    fn panel_name(&self) -> &'static str {
        "env"
    }

    fn zoomable(&self, _cx: &App) -> bool {
        false
    }
}

impl EventEmitter<PanelEvent> for EnvPlayground {}

impl Focusable for EnvPlayground {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Playground for EnvPlayground {
    fn tab_label(&self, cx: &App) -> SharedString {
        if self.is_shared() {
            return "All Environments".into();
        }
        self.name(cx).into()
    }

    fn has_unsaved_changes(&self, _cx: &App) -> bool {
        self.is_dirty()
    }

    fn save_changes(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.save(cx);
    }

    fn tab_prefix(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> Option<AnyElement> {
        Some(method_tag("ENV").into_any_element())
    }

    fn tab_suffix(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.is_dirty() {
            return None;
        }
        Some(crate::ui::dirty_dot(cx).into_any_element())
    }
}

impl crate::table_paste::FillRows for EnvPlayground {
    fn fill_rows(
        &mut self,
        at: usize,
        rows: Vec<crate::pasted_rows::PastedRow>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((first, rest)) = crate::table_paste::first_and_rest(rows) else {
            return;
        };
        match self.rows.get_mut(at) {
            Some(row) => {
                row.active = first.active;
                let key = row.key.clone();
                let value = row.value.clone();
                key.update(cx, |state, cx| state.set_value(first.key, window, cx));
                value.update(cx, |state, cx| state.set_value(first.value, window, cx));
            }
            None => {
                let row = self.pasted_row(&first, window, cx);
                self.rows.push(row);
            }
        }
        let next = (at + 1).min(self.rows.len());
        for (offset, pasted) in rest.iter().enumerate() {
            let row = self.pasted_row(pasted, window, cx);
            self.rows.insert(next + offset, row);
        }
        self.evaluate_dirty(cx);
        cx.notify();
    }
}
