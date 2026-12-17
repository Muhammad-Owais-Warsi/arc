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
use super::report::{
    HIGHEST_RATE, LONGEST_SECONDS, Plan, Report, USUAL_RATE, USUAL_SECONDS,
};
use super::rows::{Column, Filter, Sort, rows};
use super::sample::{Outcome, Sample};
use crate::dock::tabs::Playground;
use crate::fs;
use crate::fs::request::RequestFileContent;
use crate::http::HttpRequest;
use crate::playground::RequestPlayground;
use crate::ui::method_tag;

const REFRESH_EVERY: Duration = Duration::from_millis(200);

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

    pub fn request(&self, cx: &App) -> RequestFileContent {
        match self.source.as_ref().and_then(WeakEntity::upgrade) {
            Some(source) => source.read(cx).current_content(cx),
            None => {
                serde_json::from_value(fs::request::read(Path::new(&self.path)).unwrap_or_default())
                    .unwrap_or_default()
            }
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
            self.url
                .update(cx, |input, cx| input.set_value(url.to_string(), window, cx));
        }
        &self.url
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
        let request = HttpRequest::from_file_content(&self.request(cx));
        let Run { stop, mut events } = engine::start(request, self.plan);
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
