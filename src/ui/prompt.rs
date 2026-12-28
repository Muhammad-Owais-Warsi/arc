use std::rc::Rc;

use gpui_kit::*;

type Run = Rc<dyn Fn(&mut Window, &mut App)>;

pub struct Choice {
    label: SharedString,
    run: Run,
    cancels: bool,
}

impl Choice {
    pub fn new(label: impl Into<SharedString>, run: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        Self {
            label: label.into(),
            run: Rc::new(run),
            cancels: false,
        }
    }

    pub fn cancel() -> Self {
        Self {
            cancels: true,
            ..Self::new("Cancel", |_, _| {})
        }
    }

    fn button(&self) -> PromptButton {
        if self.cancels {
            PromptButton::cancel(self.label.clone())
        } else {
            PromptButton::new(self.label.clone())
        }
    }
}

pub struct Link {
    label: SharedString,
    url: &'static str,
}

impl Link {
    pub fn new(label: impl Into<SharedString>, url: &'static str) -> Self {
        Self {
            label: label.into(),
            url,
        }
    }
}

pub fn prompt(
    window: &mut Window,
    cx: &mut App,
    message: impl Into<SharedString>,
    detail: Option<SharedString>,
    choices: Vec<Choice>,
) {
    show(window, cx, PromptLevel::Warning, message.into(), detail, choices);
}

pub fn notice(
    window: &mut Window,
    cx: &mut App,
    message: impl Into<SharedString>,
    detail: impl Into<SharedString>,
    link: Option<Link>,
) {
    let mut choices = vec![Choice::new("OK", |_, _| {})];
    if let Some(link) = link {
        let url = link.url;
        choices.push(Choice::new(link.label, move |_, cx| cx.open_url(url)));
    }
    show(window, cx, PromptLevel::Info, message.into(), Some(detail.into()), choices);
}

fn show(
    window: &mut Window,
    cx: &mut App,
    level: PromptLevel,
    message: SharedString,
    detail: Option<SharedString>,
    choices: Vec<Choice>,
) {
    if crate::background_window::in_background() {
        eprintln!("[prompt] {message}\n{}", detail.as_deref().unwrap_or_default());
        return;
    }
    let buttons: Vec<PromptButton> = choices.iter().map(Choice::button).collect();
    let answer = window.prompt(level, &message, detail.as_deref(), &buttons, cx);
    window
        .spawn(cx, async move |cx| {
            let Ok(picked) = answer.await else {
                return;
            };
            if let Some(choice) = choices.get(picked) {
                let run = choice.run.clone();
                cx.update(|window, cx| run(window, cx)).ok();
            }
        })
        .detach();
}
