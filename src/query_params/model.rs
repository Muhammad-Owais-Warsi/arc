use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::*;

use crate::ui::draft_row::{Draft, DraftTable};

pub enum QueryParamsEvent {
    Changed,
}

impl EventEmitter<QueryParamsEvent> for QueryParams {}

#[derive(Clone)]
struct Param {
    key: Entity<InputState>,
    value: Entity<InputState>,
    active: bool,
}

pub struct QueryParams {
    rows: Vec<Param>,
    draft: Option<Draft>,
    pub scroll: UniformListScrollHandle,
}

impl QueryParams {
    pub fn new() -> Self {
        Self {
            rows: vec![],
            draft: None,
            scroll: UniformListScrollHandle::new(),
        }
    }

    pub fn matches(&self, saved: &[crate::fs::request::KeyValue], cx: &App) -> bool {
        self.rows.len() == saved.len()
            && self.rows.iter().zip(saved).all(|(row, kv)| {
                row.active == kv.active
                    && row.key.read(cx).value().as_ref() == kv.key
                    && row.value.read(cx).value().as_ref() == kv.value
            })
    }

    pub fn rows(&self, cx: &App) -> Vec<(String, String, bool)> {
        self.rows
            .iter()
            .map(|p| {
                (
                    p.key.read(cx).value().to_string(),
                    p.value.read(cx).value().to_string(),
                    p.active,
                )
            })
            .collect()
    }

    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    pub fn row_input(&self, ix: usize) -> Option<(Entity<InputState>, Entity<InputState>, bool)> {
        self.rows.get(ix).map(|p| (p.key.clone(), p.value.clone(), p.active))
    }

    pub fn add_row(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let key = cx.new(|cx| InputState::new(window, cx));
        let value = cx.new(|cx| InputState::new(window, cx));
        self.adopt(key, value, window, cx);
    }
}

impl DraftTable for QueryParams {
    fn draft_slot(&mut self) -> &mut Option<Draft> {
        &mut self.draft
    }

    fn adopt(&mut self, key: Entity<InputState>, value: Entity<InputState>, window: &mut Window, cx: &mut Context<Self>) {
        self.watch(key.clone(), value.clone(), window, cx);
        self.rows.push(Param {
            key,
            value,
            active: true,
        });
        cx.emit(QueryParamsEvent::Changed);
        cx.notify();
    }
}

impl QueryParams {
    pub fn remove_row(&mut self, ix: usize, cx: &mut Context<Self>) {
        if ix < self.rows.len() {
            self.rows.remove(ix);
            cx.emit(QueryParamsEvent::Changed);
            cx.notify();
        }
    }

    pub fn set_row_active(&mut self, ix: usize, active: bool, cx: &mut Context<Self>) {
        if let Some(row) = self.rows.get(ix) {
            self.rows[ix] = Param {
                key: row.key.clone(),
                value: row.value.clone(),
                active,
            };
            cx.emit(QueryParamsEvent::Changed);
            cx.notify();
        }
    }

    fn pasted_row(
        &mut self,
        pasted: &crate::pasted_rows::PastedRow,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Param {
        let key = cx.new(|cx| InputState::new(window, cx).default_value(pasted.key.clone()));
        let value = cx.new(|cx| InputState::new(window, cx).default_value(pasted.value.clone()));
        crate::fs::env_tokens::sync_tokens(&value, window, cx);
        self.watch(key.clone(), value.clone(), window, cx);
        Param {
            key,
            value,
            active: pasted.active,
        }
    }

    fn watch(
        &mut self,
        key: Entity<InputState>,
        value: Entity<InputState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.subscribe_in(&key, window, |_, state, event, window, cx| {
            if matches!(event, InputEvent::Change) {
                crate::fs::env_tokens::sync_tokens(state, window, cx);
                cx.emit(QueryParamsEvent::Changed);
            }
        })
        .detach();
        cx.subscribe_in(&value, window, |_, state, event, window, cx| {
            if matches!(event, InputEvent::Change) {
                crate::fs::env_tokens::sync_tokens(state, window, cx);
                cx.emit(QueryParamsEvent::Changed);
            }
        })
        .detach();
    }

    pub fn load_from_json(
        &mut self,
        data: &serde_json::Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(arr) = data.get("params").and_then(|v| v.as_array()) {
            let rows: Vec<Param> = arr
                .iter()
                .map(|item| {
                    let key_str = item.get("key").and_then(|v| v.as_str()).unwrap_or("");
                    let val_str = item.get("value").and_then(|v| v.as_str()).unwrap_or("");
                    let active = item.get("active").and_then(|v| v.as_bool()).unwrap_or(true);
                    let key = cx.new(|cx| InputState::new(window, cx).default_value(key_str));
                    let value = cx.new(|cx| InputState::new(window, cx).default_value(val_str));
                    Param { key, value, active }
                })
                .collect();

            self.rows = rows;
            for row in &self.rows {
                crate::fs::env_tokens::sync_tokens(&row.value, window, cx);
            }
            let watched: Vec<(Entity<InputState>, Entity<InputState>)> = self
                .rows
                .iter()
                .map(|p| (p.key.clone(), p.value.clone()))
                .collect();
            for (key, value) in watched {
                self.watch(key, value, window, cx);
            }
        }
    }
}

impl crate::table_paste::FillRows for QueryParams {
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
        cx.emit(QueryParamsEvent::Changed);
        cx.notify();
    }
}
