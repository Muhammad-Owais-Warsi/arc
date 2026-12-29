use std::path::Path;
use std::time::{Duration, Instant};

use gpui_kit::base::dock::{Panel, PanelEvent};
use gpui_kit::component::input::InputState;
use gpui_kit::*;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::sync::mpsc::error::TryRecvError;
use serde_json::Value;
use tokio_util::sync::CancellationToken;

use super::digest::{Pick, digest, page};
use super::engine::{self, Event, Run};
use super::export::{self, Format, Icons, Look};
use super::report::{
    HIGHEST_RATE, LONGEST_SECONDS, Plan, Report, USUAL_RATE, USUAL_SECONDS,
};
use super::rows::{Column, Filter, Sort, rows};
use super::sample::{Outcome, Sample};
use crate::dock::tabs::Playground;
use crate::fs;
use crate::fs::request::RequestFileContent;
use crate::playground::RequestPlayground;
use crate::ui::method_tag;

#[path = "past.rs"]
mod past;

pub(super) use past::{Baseline, run_label};

const REFRESH_EVERY: Duration = Duration::from_millis(200);

fn hex(color: Hsla) -> String {
    let color = Rgba::from(color);
    let channel = |value: f32| (value.clamp(0., 1.) * 255.).round() as u8;
    format!("#{:02x}{:02x}{:02x}", channel(color.r), channel(color.g), channel(color.b))
}

fn look(method: &str, cx: &App) -> Look {
    use gpui_kit::component::ActiveTheme;
    let theme = cx.theme();
    Look {
        ui_font: theme.font_family.to_string(),
        mono_font: theme.mono_font_family.to_string(),
        font_faces: font_faces(),
        font_size: f32::from(theme.font_size),
        radius: f32::from(theme.radius),
        background: hex(theme.background),
        foreground: hex(theme.foreground),
        muted: hex(theme.muted_foreground),
        border: hex(theme.border),
        input: hex(theme.background),
        secondary: hex(theme.secondary),
        table_head: hex(theme.table_head),
        table_head_foreground: hex(theme.table_head_foreground),
        row_border: hex(theme.table_row_border),
        hover: hex(theme.list_hover),
        active: hex(theme.list_active),
        success: hex(theme.success),
        danger: hex(theme.danger),
        method: hex(crate::ui::method_color(method, cx)),
        primary: hex(theme.primary),
        primary_foreground: hex(theme.primary_foreground),
        divider: blend(theme.primary_foreground, 0.25, theme.primary),
        tint: blend(theme.primary, 0.1, theme.background),
        grid: hex(theme.chart_grid),
        input_background: hex(theme.input_background()),
        icons: icons(),
        p50: hex(theme.chart_3),
        p95: hex(theme.chart_2),
        p99: hex(theme.chart_4),
        sent: hex(theme.chart_2),
        failed: hex(theme.danger),
    }
}

fn blend(top: Hsla, share: f32, base: Hsla) -> String {
    let (top, base) = (Rgba::from(top), Rgba::from(base));
    let mix = |a: f32, b: f32| a * share + b * (1. - share);
    hex(Hsla::from(Rgba {
        r: mix(top.r, base.r),
        g: mix(top.g, base.g),
        b: mix(top.b, base.b),
        a: 1.,
    }))
}

fn icons() -> Icons {
    let icon = |name: &str| {
        crate::assets::Assets::get(&format!("icons/{name}.svg"))
            .map(|file| String::from_utf8_lossy(&file.data).into_owned())
            .unwrap_or_default()
    };
    Icons {
        send: icon("send"),
        chevron_down: icon("chevron-down"),
        info: icon("info"),
        minus: icon("minus"),
        plus: icon("plus"),
        arrow_up: icon("arrow-up"),
        arrow_down: icon("arrow-down"),
    }
}

fn font_faces() -> String {
    use base64::Engine;
    let faces = [
        ("IBM Plex Sans", "fonts/ibm-plex-sans/IBMPlexSans-Regular.ttf"),
        ("Lilex", "fonts/lilex/Lilex-Regular.ttf"),
    ];
    faces
        .iter()
        .filter_map(|(family, path)| {
            let file = crate::assets::Assets::get(path)?;
            let data = base64::engine::general_purpose::STANDARD.encode(file.data);
            Some(format!(
                "@font-face{{font-family:'{family}';src:url(data:font/ttf;base64,{data}) format('truetype')}}"
            ))
        })
        .collect()
}

fn file_stem(name: &str) -> String {
    let stem: String = name
        .chars()
        .map(|ch| if ch.is_alphanumeric() || ch == '-' || ch == '_' { ch } else { '-' })
        .collect();
    match stem.trim_matches('-') {
        "" => "request".into(),
        trimmed => trimmed.into(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Progress {
    Unstarted,
    Running,
    Finished,
    Stopped,
}

impl Progress {
    fn label(self) -> &'static str {
        match self {
            Self::Unstarted => "not started",
            Self::Running => "running",
            Self::Finished => "finished",
            Self::Stopped => "stopped early",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Listing {
    Requests,
    Slowest,
    Errors,
}

impl Listing {
    pub(super) const ALL: [Self; 3] = [Self::Requests, Self::Slowest, Self::Errors];

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Requests => "Requests",
            Self::Slowest => "Slowest",
            Self::Errors => "Errors",
        }
    }
}

pub struct StressTesting {
    source: Option<WeakEntity<RequestPlayground>>,
    path: String,
    tab_name: String,
    rate: Entity<InputState>,
    seconds: Entity<InputState>,
    url: Entity<InputState>,
    stop: Option<CancellationToken>,
    started_at: Option<Instant>,
    refreshing: Option<Task<()>>,
    focus: FocusHandle,
    pub(super) progress: Progress,
    pub(super) elapsed: Duration,
    pub(super) plan: Plan,
    sends: Vec<f64>,
    began_at: i64,
    history: Vec<super::history::RunSummary>,
    viewing: Option<super::history::RunSummary>,
    latest: Option<past::Snapshot>,
    past: Option<past::Snapshot>,
    baseline: Option<Baseline>,
    pub(super) samples: Vec<Sample>,
    pub(super) report: Report,
    pub(super) listing: Listing,
    pub(super) filter: Filter,
    pub(super) sort: Sort,
    pub(super) rows: Vec<usize>,
    pub(super) inspected: Option<usize>,
    pub(super) list_scroll: UniformListScrollHandle,
    pub(super) page_scroll: ScrollHandle,
    pub(super) errors_scroll: ScrollHandle,
    pub(super) detail_scroll: ScrollHandle,
}

impl StressTesting {
    pub fn new(
        source: Option<WeakEntity<RequestPlayground>>,
        path: String,
        name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut counter = |usual: usize, highest: usize| {
            cx.new(|cx| {
                InputState::new(window, cx)
                    .default_value(usual.to_string())
                    .step(1.)
                    .min(1.)
                    .max(highest as f64)
            })
        };
        let rate = counter(USUAL_RATE, HIGHEST_RATE);
        let seconds = counter(USUAL_SECONDS as usize, LONGEST_SECONDS as usize);
        Self {
            source,
            path,
            tab_name: name,
            rate,
            seconds,
            url: cx.new(|cx| InputState::new(window, cx)),
            stop: None,
            started_at: None,
            refreshing: None,
            focus: cx.focus_handle(),
            progress: Progress::Unstarted,
            elapsed: Duration::ZERO,
            plan: Plan::default(),
            sends: Vec::new(),
            began_at: 0,
            history: Vec::new(),
            viewing: None,
            latest: None,
            past: None,
            baseline: None,
            samples: Vec::new(),
            report: Report::default(),
            listing: Listing::Requests,
            filter: Filter::default(),
            sort: Sort::IN_ORDER,
            rows: Vec::new(),
            inspected: None,
            list_scroll: UniformListScrollHandle::new(),
            page_scroll: ScrollHandle::new(),
            errors_scroll: ScrollHandle::new(),
            detail_scroll: ScrollHandle::new(),
        }
    }

    pub fn is_for(&self, request: Option<&Entity<RequestPlayground>>, path: Option<&str>) -> bool {
        let source = self.source.as_ref().map(|source| source.entity_id());
        (source.is_some() && source == request.map(Entity::entity_id))
            || path.is_some_and(|path| path == self.path)
    }

    pub fn prepare(
        &mut self,
        request: &Entity<RequestPlayground>,
        plan: Plan,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.source = Some(request.downgrade());
        let counters = [
            (&self.rate, plan.rate.to_string()),
            (&self.seconds, plan.seconds.to_string()),
        ];
        for (input, value) in counters {
            input.update(cx, |input, cx| input.set_value(value, window, cx));
        }
        cx.notify();
    }

    pub fn digest(&self) -> Option<Value> {
        (self.progress != Progress::Unstarted)
            .then(|| digest(&self.report, &self.plan, self.progress.label()))
    }

    pub fn page(&self, pick: Pick, offset: usize) -> Value {
        page(&self.samples, pick, offset)
    }

    pub fn file(&self) -> Option<&Path> {
        Some(Path::new(&self.path)).filter(|path| !self.path.is_empty() && path.is_file())
    }

    pub fn request(&self, cx: &App) -> RequestFileContent {
        match self.source.as_ref().and_then(WeakEntity::upgrade) {
            Some(source) => source.read(cx).sent_content(cx),
            None => fs::workspace::with_folders(
                fs::request::load(Path::new(&self.path)),
                Some(Path::new(&self.path)),
            ),
        }
    }

    pub(super) fn planned(&self, cx: &App) -> Plan {
        let number = |input: &Entity<InputState>| input.read(cx).value().trim().parse::<f64>().ok();
        let rate = number(&self.rate).map_or(USUAL_RATE, |rate| rate as usize);
        let seconds = number(&self.seconds).map_or(USUAL_SECONDS, |seconds| seconds as u64);
        Plan {
            rate: rate.clamp(1, HIGHEST_RATE),
            seconds: seconds.clamp(1, LONGEST_SECONDS),
        }
    }

    pub(super) fn rate_input(&self) -> &Entity<InputState> {
        &self.rate
    }

    pub(super) fn seconds_input(&self) -> &Entity<InputState> {
        &self.seconds
    }

    pub(super) fn url_input(
        &self,
        url: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> &Entity<InputState> {
        if self.url.read(cx).value() != url {
            let tokenized = crate::fs::env_tokens::tokenize(url);
            self.url
                .update(cx, |input, cx| input.set_value(tokenized, window, cx));
        }
        &self.url
    }

    pub(super) fn can_export(&self) -> bool {
        matches!(self.progress, Progress::Finished | Progress::Stopped)
    }

    pub fn export_text(&self, format: Format, cx: &App) -> Option<String> {
        if !self.can_export() {
            return None;
        }
        let content = self.request(cx);
        let hide = crate::agent::secret_hider(&content, self.file());
        let samples: Vec<Sample> = self
            .samples
            .iter()
            .cloned()
            .map(|mut sample| {
                sample.detail = hide(&sample.detail);
                sample
            })
            .collect();
        let mut report = self.report.clone();
        for group in &mut report.outcomes {
            group.example = hide(&group.example);
        }
        let url = hide(&fs::variables::scope_for(self.file(), &content.variables).interpolate(&content.url));
        let exported_at = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
        let run = export::Run {
            method: &content.method,
            url: &url,
            state: self.progress.label(),
            remark: self.remark(),
            exported_at: &exported_at,
            version: env!("CARGO_PKG_VERSION"),
            plan: &self.plan,
            report: &report,
            samples: &samples,
        };
        Some(run.render(format, &look(&content.method, cx)))
    }

    pub fn export_name(&self, format: Format) -> String {
        format!("{}-stress-test.{}", file_stem(&self.tab_name), format.extension())
    }

    pub(super) fn export(&self, format: Format, cx: &mut Context<Self>) {
        let Some(text) = self.export_text(format, cx) else {
            return;
        };
        if format == Format::Summary {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
            crate::toast::root::ToastRoot::show(
                cx,
                crate::toast::view::ToastVariant::Success,
                "Summary copied".into(),
            );
            return;
        }
        let name = self.export_name(format);
        cx.spawn(async move |_, cx| {
            let Some(handle) = rfd::AsyncFileDialog::new()
                .set_file_name(&name)
                .save_file()
                .await
            else {
                return;
            };
            let path = handle.path().to_path_buf();
            let written = cx
                .background_executor()
                .spawn(async move { fs::atomic::write(&path, text) })
                .await;
            let _ = cx.update(|cx| match written {
                Ok(()) => crate::toast::root::ToastRoot::show(
                    cx,
                    crate::toast::view::ToastVariant::Success,
                    format!("{} saved", format.label()).into(),
                ),
                Err(err) => crate::toast::root::ToastRoot::show_detail(
                    cx,
                    crate::toast::view::ToastVariant::Error,
                    format!("Could not save {}", format.label()).into(),
                    err.to_string().into(),
                ),
            });
        })
        .detach();
    }

    pub fn is_running(&self) -> bool {
        self.progress == Progress::Running
    }

    pub(super) fn toggle(&mut self, cx: &mut Context<Self>) {
        if self.is_running() {
            self.halt(cx);
        } else {
            self.start(cx);
        }
    }

    pub fn start(&mut self, cx: &mut Context<Self>) {
        self.plan = self.planned(cx);
        let mut request = fs::variables::request_for(&self.request(cx), self.file());
        request.cookies = crate::fs::workspace::cookie_jar();
        let Run { stop, mut events } = engine::start(request, self.plan);
        self.began();
        self.stop = Some(stop);
        self.started_at = Some(Instant::now());
        self.progress = Progress::Running;
        self.elapsed = Duration::ZERO;
        self.sends.clear();
        self.samples.clear();
        self.inspected = None;
        self.filter = Filter::default();
        self.page_scroll.set_offset(Point::default());
        self.refresh();
        self.refreshing = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(REFRESH_EVERY).await;
                let is_open = this
                    .update(cx, |this, cx| this.collect(&mut events, cx))
                    .unwrap_or(false);
                if !is_open {
                    break;
                }
            }
        }));
        cx.notify();
    }

    pub fn halt(&mut self, cx: &mut Context<Self>) {
        if let Some(stop) = self.stop.take() {
            stop.cancel();
        }
        self.progress = Progress::Stopped;
        cx.notify();
    }

    fn collect(&mut self, incoming: &mut UnboundedReceiver<Event>, cx: &mut Context<Self>) -> bool {
        self.elapsed = self
            .started_at
            .map_or(self.elapsed, |started| started.elapsed());
        let is_open = loop {
            match incoming.try_recv() {
                Ok(Event::Sent(at)) => self.sends.push(at),
                Ok(Event::Finished(sample)) => self.samples.push(sample),
                Err(TryRecvError::Empty) => break true,
                Err(TryRecvError::Disconnected) => break false,
            }
        };
        if !is_open {
            self.stop = None;
            self.started_at = None;
            if self.is_running() {
                self.progress = Progress::Finished;
            }
        }
        self.refresh();
        if !is_open {
            self.record(cx);
        }
        cx.notify();
        is_open
    }

    fn refresh(&mut self) {
        self.report = Report::of(
            &self.sends,
            &self.samples,
            &self.plan,
            self.elapsed.as_secs_f64(),
        );
        self.arrange();
    }

    fn arrange(&mut self) {
        self.rows = rows(&self.samples, &self.filter, self.sort);
    }

    pub(super) fn show(&mut self, listing: Listing, cx: &mut Context<Self>) {
        self.listing = listing;
        match listing {
            Listing::Requests => self.sort = Sort::IN_ORDER,
            Listing::Slowest => self.sort = Sort::SLOWEST,
            Listing::Errors => {}
        }
        self.rearranged(cx);
    }

    pub(super) fn sort_by(&mut self, column: Column, cx: &mut Context<Self>) {
        self.sort = self.sort.toggled(column);
        self.rearranged(cx);
    }

    pub(super) fn narrow(&mut self, filter: Filter, cx: &mut Context<Self>) {
        self.filter = filter;
        if self.listing == Listing::Errors {
            self.listing = Listing::Requests;
            self.sort = Sort::IN_ORDER;
        }
        self.rearranged(cx);
    }

    pub(super) fn narrow_to_outcome(&mut self, outcome: Outcome, cx: &mut Context<Self>) {
        let chosen = (self.filter.outcome != Some(outcome)).then_some(outcome);
        let filter = Filter {
            outcome: chosen,
            ..self.filter.clone()
        };
        self.narrow(filter, cx);
    }

    fn rearranged(&mut self, cx: &mut Context<Self>) {
        self.arrange();
        self.list_scroll.scroll_to_item(0, ScrollStrategy::Top);
        cx.notify();
    }

    pub(super) fn inspect(&mut self, number: Option<usize>, cx: &mut Context<Self>) {
        self.inspected = number;
        self.detail_scroll.set_offset(Point::default());
        cx.notify();
    }

    pub(super) fn inspected_sample(&self) -> Option<&Sample> {
        let number = self.inspected?;
        self.samples.iter().find(|sample| sample.number == number)
    }
}

impl Drop for StressTesting {
    fn drop(&mut self) {
        if let Some(stop) = &self.stop {
            stop.cancel();
        }
    }
}

impl Panel for StressTesting {
    fn panel_name(&self) -> &'static str {
        "stress"
    }

    fn zoomable(&self, _cx: &App) -> bool {
        false
    }
}

impl EventEmitter<PanelEvent> for StressTesting {}

impl Focusable for StressTesting {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Playground for StressTesting {
    fn tab_label(&self, _cx: &App) -> SharedString {
        self.tab_name.clone().into()
    }

    fn tab_prefix(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> Option<AnyElement> {
        Some(method_tag("STRESS TEST").into_any_element())
    }
}
