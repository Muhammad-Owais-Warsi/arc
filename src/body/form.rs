use gpui_kit::component::IndexPath;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::select::{SelectEvent, SelectState};
use gpui_kit::*;

use crate::fs::request::FormField;
use crate::ui::draft_row::{Draft, DraftTable};

pub enum FormFieldsEvent {
    Changed,
}

impl EventEmitter<FormFieldsEvent> for FormFields {}

const FIELD_KINDS: [&str; 2] = ["Text", "File"];

#[derive(Clone)]
struct FormRow {
    key: Entity<InputState>,
    value: Entity<InputState>,
    kind: Entity<SelectState<Vec<String>>>,
    active: bool,
    file: bool,
}

pub struct FormFields {
    rows: Vec<FormRow>,
    draft: Option<Draft>,
    multipart: bool,
    preview_row: Option<usize>,
    hover_badge: Option<usize>,
    hover_preview: Option<usize>,
    close_epoch: u64,
    pub scroll: UniformListScrollHandle,
}

impl FormFields {
    pub fn new() -> Self {
        Self {
            rows: vec![],
            draft: None,
            multipart: false,
            preview_row: None,
            hover_badge: None,
            hover_preview: None,
            close_epoch: 0,
            scroll: UniformListScrollHandle::new(),
        }
    }

    pub fn set_multipart(&mut self, multipart: bool) {
        self.multipart = multipart;
    }

    pub fn is_multipart(&self) -> bool {
        self.multipart
    }

    pub fn preview_row(&self) -> Option<usize> {
        self.preview_row
    }

    pub fn set_hover(&mut self, ix: usize, on_preview: bool, hovered: bool, cx: &mut Context<Self>) {
        let slot = if on_preview {
            &mut self.hover_preview
        } else {
            &mut self.hover_badge
        };
        *slot = hovered.then_some(ix);

        if self.hover_badge == Some(ix) || self.hover_preview == Some(ix) {
            if self.preview_row != Some(ix) {
                self.preview_row = Some(ix);
                cx.notify();
            }
            return;
        }

        self.close_epoch += 1;
        let epoch = self.close_epoch;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(220))
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.close_epoch == epoch
                    && this.hover_badge != Some(ix)
                    && this.hover_preview != Some(ix)
                    && this.preview_row == Some(ix)
                {
                    this.preview_row = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub fn matches(&self, saved: &[FormField], cx: &App) -> bool {
        self.rows.len() == saved.len()
            && self.rows.iter().zip(saved).all(|(row, field)| {
                row.active == field.active
                    && row.file == field.file
                    && row.key.read(cx).value().as_ref() == field.key
                    && row.value.read(cx).value().as_ref() == field.value
            })
    }

    pub fn fields(&self, cx: &App) -> Vec<FormField> {
        self.rows
            .iter()
            .map(|row| FormField {
                key: row.key.read(cx).value().to_string(),
                value: row.value.read(cx).value().to_string(),
                active: row.active,
                file: row.file,
            })
            .collect()
    }

    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    pub fn row_input(
        &self,
        ix: usize,
    ) -> Option<(
        Entity<InputState>,
        Entity<InputState>,
        Entity<SelectState<Vec<String>>>,
        bool,
        bool,
    )> {
        self.rows
            .get(ix)
            .map(|row| (row.key.clone(), row.value.clone(), row.kind.clone(), row.active, row.file))
    }

    fn kind_select(
        file: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<SelectState<Vec<String>>> {
        cx.new(|cx| {
            SelectState::new(
                FIELD_KINDS.iter().map(|k| k.to_string()).collect::<Vec<_>>(),
                Some(IndexPath::default().row(usize::from(file))),
                window,
                cx,
            )
        })
    }

    fn watch_kind(
        &mut self,
        kind: Entity<SelectState<Vec<String>>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.subscribe_in(&kind, window, |this: &mut Self, state, event, _window, cx| {
            if let SelectEvent::Confirm(Some(label)) = event {
                let file = label == "File";
                if let Some(ix) = this.rows.iter().position(|row| row.kind == *state) {
                    if this.rows[ix].file != file {
                        this.rows[ix].file = file;
                        cx.emit(FormFieldsEvent::Changed);
                        cx.notify();
                    }
                }
            }
        })
        .detach();
    }

    pub fn clear_file(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.rows.get(ix) else {
            return;
        };
        let input = row.value.clone();
        input.update(cx, |state, cx| state.set_value("", window, cx));
        self.preview_row = None;
        self.hover_badge = None;
        self.hover_preview = None;
        cx.emit(FormFieldsEvent::Changed);
        cx.notify();
    }

    pub fn pick_file(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.rows.get(ix) else {
            return;
        };
        let input = row.value.clone();
        cx.spawn_in(window, async move |this, cx| {
            let Some(handle) = rfd::AsyncFileDialog::new().pick_file().await else {
                return;
            };
            let path = handle.path().to_string_lossy().to_string();
            let _ = this.update_in(cx, |this, window, cx| {
                input.update(cx, |state, cx| state.set_value(path, window, cx));
                cx.emit(FormFieldsEvent::Changed);
                cx.notify();
            });
        })
        .detach();
    }

    pub fn add_row(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let key = cx.new(|cx| InputState::new(window, cx));
        let value = cx.new(|cx| InputState::new(window, cx));
        self.adopt(key, value, window, cx);
    }
}

impl DraftTable for FormFields {
    fn draft_slot(&mut self) -> &mut Option<Draft> {
        &mut self.draft
    }

    fn adopt(&mut self, key: Entity<InputState>, value: Entity<InputState>, window: &mut Window, cx: &mut Context<Self>) {
        let kind = Self::kind_select(false, window, cx);
        self.watch(key.clone(), value.clone(), window, cx);
        self.watch_kind(kind.clone(), window, cx);
        self.rows.push(FormRow {
            key,
            value,
            kind,
            active: true,
            file: false,
        });
        cx.emit(FormFieldsEvent::Changed);
        cx.notify();
    }
}

impl FormFields {
    pub fn remove_row(&mut self, ix: usize, cx: &mut Context<Self>) {
        if ix < self.rows.len() {
            self.rows.remove(ix);
            cx.emit(FormFieldsEvent::Changed);
            cx.notify();
        }
    }

    pub fn set_row_active(&mut self, ix: usize, active: bool, cx: &mut Context<Self>) {
        if let Some(row) = self.rows.get_mut(ix) {
            row.active = active;
            cx.emit(FormFieldsEvent::Changed);
            cx.notify();
        }
    }

    fn pasted_row(
        &mut self,
        pasted: &crate::pasted_rows::PastedRow,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> FormRow {
        let key = cx.new(|cx| InputState::new(window, cx).default_value(pasted.key.clone()));
        let value = cx.new(|cx| InputState::new(window, cx).default_value(pasted.value.clone()));
        let kind = Self::kind_select(pasted.file, window, cx);
        crate::fs::env_tokens::sync_tokens(&value, window, cx);
        self.watch(key.clone(), value.clone(), window, cx);
        self.watch_kind(kind.clone(), window, cx);
        FormRow {
            key,
            value,
            kind,
            active: pasted.active,
            file: pasted.file,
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
                cx.emit(FormFieldsEvent::Changed);
            }
        })
        .detach();
        cx.subscribe_in(&value, window, |_, state, event, window, cx| {
            if matches!(event, InputEvent::Change) {
                crate::fs::env_tokens::sync_tokens(state, window, cx);
                cx.emit(FormFieldsEvent::Changed);
            }
        })
        .detach();
    }

    pub fn load(&mut self, saved: &[FormField], window: &mut Window, cx: &mut Context<Self>) {
        self.rows = saved
            .iter()
            .map(|field| FormRow {
                key: cx.new(|cx| InputState::new(window, cx).default_value(&field.key)),
                value: cx.new(|cx| InputState::new(window, cx).default_value(&field.value)),
                kind: Self::kind_select(field.file, window, cx),
                active: field.active,
                file: field.file,
            })
            .collect();

        for row in &self.rows {
            crate::fs::env_tokens::sync_tokens(&row.value, window, cx);
        }

        let watched: Vec<(
            Entity<InputState>,
            Entity<InputState>,
            Entity<SelectState<Vec<String>>>,
        )> = self
            .rows
            .iter()
            .map(|row| (row.key.clone(), row.value.clone(), row.kind.clone()))
            .collect();
        for (key, value, kind) in watched {
            self.watch(key, value, window, cx);
            self.watch_kind(kind, window, cx);
        }
    }
}

impl crate::table_paste::FillRows for FormFields {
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
        if at < self.rows.len() {
            let row = self.pasted_row(&first, window, cx);
            self.rows[at] = row;
        } else {
            let row = self.pasted_row(&first, window, cx);
            self.rows.push(row);
        }
        let next = (at + 1).min(self.rows.len());
        for (offset, pasted) in rest.iter().enumerate() {
            let row = self.pasted_row(pasted, window, cx);
            self.rows.insert(next + offset, row);
        }
        cx.emit(FormFieldsEvent::Changed);
        cx.notify();
    }
}
