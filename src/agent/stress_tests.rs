use std::time::Duration;

use gpui_kit::*;
use serde_json::json;

use super::bridge::{Reply, confirm_showing, departure, masks_for, on_panel};
use super::panel_model::AgentPanel;
use super::redact::mask;
use super::tools::{ReadStressTest, RequestOrder, RunStressTest};
use crate::playground::RequestPlayground;
use crate::stress::{Pick, Plan, StressTesting};

const CHECK_PAUSE: Duration = Duration::from_millis(250);
const SAFE_METHODS: &[&str] = &["GET", "HEAD", "OPTIONS"];

pub(super) async fn run_stress_test(
    panel: &WeakEntity<AgentPanel>,
    run: RunStressTest,
    cx: &mut AsyncWindowContext,
) -> Reply {
    let plan = Plan::checked(run.requests_per_second, run.seconds)?;
    let asked = on_panel(panel, cx, |panel, window, cx| {
        let playground = panel.bring_up(run.path.as_deref(), window, cx)?;
        let asked = departure(&playground, cx)?;
        panel.show_stress_test(&playground, plan, window, cx)?;
        Ok(asked)
    })?;
    let method = &asked.outgoing.method;
    let title = format!("Run a stress test on {}?", asked.outgoing.host);
    let pace = format!(
        "{} requests: {} a second for {} seconds",
        plan.total(),
        plan.rate,
        plan.seconds
    );
    let warning = match SAFE_METHODS.contains(&method.as_str()) {
        true => String::new(),
        false => format!("\n{method} can change data every time"),
    };
    let detail = format!("{method} {}\n{pace}{warning}", asked.content.url);
    confirm_showing(panel, title, detail, asked.facts.clone(), cx).await?;
    let test = on_panel(panel, cx, |panel, window, cx| {
        if !departure(&asked.playground, cx)?.matches(&asked) {
            return Err("The request changed while it waited, so the test was not started".into());
        }
        let test = panel.show_stress_test(&asked.playground, plan, window, cx)?;
        test.update(cx, |test, cx| test.start(cx));
        Ok(test.downgrade())
    })?;
    wait_until_done(panel, &test, cx).await?;
    on_panel(panel, cx, |_, _, cx| {
        let test = test.upgrade().ok_or("The stress test was closed")?;
        describe(&test, None, cx)
    })
}

async fn wait_until_done(
    panel: &WeakEntity<AgentPanel>,
    test: &WeakEntity<StressTesting>,
    cx: &mut AsyncWindowContext,
) -> Result<(), String> {
    loop {
        let is_running = test
            .read_with(cx, |test, _| test.is_running())
            .map_err(|_| "The user closed the stress test before it finished")?;
        if !is_running {
            return Ok(());
        }
        if let Err(reason) = on_panel(panel, cx, |panel, _, _| panel.check_working()) {
            let _ = test.update(cx, |test, cx| test.halt(cx));
            return Err(reason);
        }
        cx.background_executor().timer(CHECK_PAUSE).await;
    }
}

fn describe(
    test: &Entity<StressTesting>,
    listed: Option<(RequestOrder, usize)>,
    cx: &App,
) -> Reply {
    let test = test.read(cx);
    let request = test.request(cx);
    let digest = test.digest().ok_or("This stress test has not been started yet")?;
    let listed = listed.map(|(order, offset)| {
        let pick = match order {
            RequestOrder::Slowest => Pick::Slowest,
            RequestOrder::Failed => Pick::Failed,
            RequestOrder::InOrder => Pick::InOrder,
        };
        test.page(pick, offset)
    });
    let report = json!({
        "request": {"method": request.method, "url": request.url},
        "test": digest,
        "listed": listed,
    });
    Ok(mask(&report.to_string(), &masks_for(&request, test.file())))
}

impl AgentPanel {
    pub(super) fn read_stress_test(&self, read: ReadStressTest, cx: &App) -> Reply {
        let test = self.find_stress_test(read.path.as_deref(), cx)?;
        describe(&test, Some((read.list, read.offset)), cx)
    }

    fn show_stress_test(
        &self,
        playground: &Entity<RequestPlayground>,
        plan: Plan,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<Entity<StressTesting>, String> {
        let focused = window.focused(cx);
        let test = self.tab_manager().clone().update(cx, |tabs, cx| {
            tabs.open_stress_test(playground, window, cx)
        });
        if let Some(focused) = focused {
            focused.focus(window, cx);
        }
        if test.read(cx).is_running() {
            return Err("A stress test of this request is already running".into());
        }
        test.update(cx, |test, cx| test.prepare(playground, plan, window, cx));
        Ok(test)
    }

    pub(super) fn find_stress_test(
        &self,
        path: Option<&str>,
        cx: &App,
    ) -> Result<Entity<StressTesting>, String> {
        let tabs = self.tab_manager().read(cx);
        let found = match path {
            Some(path) => {
                let id = self.locate(Some(path), cx)?;
                let request = tabs.request_tab(id, cx);
                let file = self.file_panel().read(cx).snapshot();
                let file = file.nodes.get(&id).map(|node| node.path.clone());
                tabs.stress_test_of(request.as_ref(), file.as_deref(), cx)
            }
            None => tabs
                .active_stress_test(cx)
                .or_else(|| tabs.stress_tests(cx).into_iter().next()),
        };
        found.ok_or_else(|| "No stress test is open for this. run_stress_test starts one".into())
    }
}
