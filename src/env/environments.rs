use gpui_kit::*;

use super::save_report;
use crate::fs;
use crate::fs::variables::Usage;

pub enum EnvironmentsEvent {
    Changed,
    OpenVariables,
}

impl EventEmitter<EnvironmentsEvent> for Environments {}

pub struct Environments {
    names: Vec<String>,
    active: String,
}

impl Environments {
    pub fn new() -> Self {
        Self {
            names: fs::env::names(),
            active: fs::env::read_active(),
        }
    }

    pub fn names(&self) -> &[String] {
        &self.names
    }

    pub fn active(&self) -> &str {
        &self.active
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.names = fs::env::names();
        self.active = fs::env::read_active();
        cx.notify();
    }

    pub fn problem_with(&self, name: &str, renaming: Option<&str>) -> Option<String> {
        let name = name.trim();
        if name.is_empty() {
            return Some("Type a name".into());
        }
        if fs::env::is_all(name) {
            return Some("“All” means every environment".into());
        }
        let taken = self
            .names
            .iter()
            .any(|known| known == name && Some(known.as_str()) != renaming);
        taken.then(|| format!("“{name}” already exists"))
    }

    pub fn activate(&mut self, name: &str, cx: &mut Context<Self>) {
        if save_report::saved(fs::env::save_active(name), cx) {
            self.changed(cx);
        }
    }

    pub fn add(&mut self, name: &str, cx: &mut Context<Self>) -> bool {
        let name = name.trim();
        if self.problem_with(name, None).is_some() {
            return false;
        }
        let added = save_report::saved(fs::env::add(name), cx);
        if added {
            self.activate(name, cx);
        }
        added
    }

    pub fn rename(&mut self, old: &str, new: &str, cx: &mut Context<Self>) -> bool {
        let new = new.trim();
        if new == old {
            return true;
        }
        if self.problem_with(new, Some(old)).is_some() {
            return false;
        }
        let renamed = save_report::saved(fs::variables::rename(old, new), cx);
        if renamed {
            self.changed(cx);
        }
        renamed
    }

    pub fn clone_of(&mut self, name: &str, cx: &mut Context<Self>) -> Option<String> {
        let copy = crate::import::write::unique_name(&format!("{name} copy"), |candidate| {
            self.names.iter().any(|kept| kept == candidate)
        });
        save_report::saved(fs::variables::clone(name, &copy), cx).then(|| {
            self.changed(cx);
            copy
        })
    }

    pub fn delete(&mut self, name: &str, cx: &mut Context<Self>) {
        if save_report::saved(fs::variables::delete(name), cx) {
            self.changed(cx);
        }
    }

    pub fn usage(&self, name: &str) -> Usage {
        fs::variables::usage(name)
    }

    pub fn open_variables(&mut self, cx: &mut Context<Self>) {
        cx.emit(EnvironmentsEvent::OpenVariables);
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        self.refresh(cx);
        cx.emit(EnvironmentsEvent::Changed);
    }
}
