#![allow(dead_code)]

#[path = "."]
mod auth {
    #[path = "../src/auth/credentials.rs"]
    pub mod credentials;
    pub use credentials::{AUTHORIZATION, Credentials, Parts, Placement, Scheme};
}

#[path = "."]
mod env {
    #[path = "../src/env/environment.rs"]
    pub mod environment;
    pub use environment::Environment;
}

#[path = "."]
mod fs {
    #[path = "../src/fs/variable.rs"]
    pub mod variable;
    #[path = "../src/fs/scope.rs"]
    pub mod scope;
    #[path = "../src/fs/secrets.rs"]
    pub mod secrets;
    #[path = "../src/fs/vault.rs"]
    pub mod vault;
    #[path = "../src/fs/atomic.rs"]
    pub mod atomic;
    #[path = "../src/fs/format.rs"]
    pub mod format;
    #[path = "../src/fs/env.rs"]
    pub mod env;
    #[path = "../src/fs/folders.rs"]
    pub mod folders;
    #[path = "../src/fs/request.rs"]
    pub mod request;
    #[path = "../src/fs/history.rs"]
    pub mod history;
    #[path = "../src/fs/shelf.rs"]
    pub mod shelf;
}

#[path = "."]
mod http {
    #[path = "../src/http/client.rs"]
    pub mod client;
    #[path = "../src/http/cookies.rs"]
    pub mod cookies;
    #[path = "../src/http/request.rs"]
    pub mod request;
    #[path = "../src/http/response.rs"]
    pub mod response;
    #[path = "../src/http/sse.rs"]
    pub mod sse;
}

#[path = "."]
mod stress {
    #[path = "../src/stress/digest.rs"]
    pub mod digest;
    #[path = "../src/stress/engine.rs"]
    pub mod engine;
    #[path = "../src/stress/report.rs"]
    pub mod report;
    #[path = "../src/stress/rows.rs"]
    pub mod rows;
    #[path = "../src/stress/sample.rs"]
    pub mod sample;
    #[path = "../src/stress/scroll.rs"]
    pub mod scroll;
}

#[path = "support/mock_server.rs"]
mod mock_server;

use http::client::HttpClient;
use http::request::HttpRequest;
use mock_server::MockServer;
use stress::digest::{Pick, digest, page};
use stress::engine::{Event, start};
use stress::report::{Plan, Report, axis_top, percentile};
use stress::rows::{Column, Filter, Sort, Span, rows};
use stress::sample::{Outcome, Sample};
use stress::scroll::{Reach, Shares, share};

const PLAN: Plan = Plan {
    rate: 10,
    seconds: 10,
};

fn sample(number: usize, outcome: Outcome, time: f64) -> Sample {
    Sample {
        number,
        sent_at: (number - 1) as f64 / 10.,
        outcome,
        wait_ms: time,
        download_ms: 0.,
        size: 10,
        detail: String::new(),
    }
}

fn sends(samples: &[Sample]) -> Vec<f64> {
    samples.iter().map(|sample| sample.sent_at).collect()
}

fn run(url: &str, plan: Plan) -> Vec<Sample> {
    let mut run = start(HttpRequest::new("GET", url), plan);
    HttpClient::runtime().block_on(async {
        let mut samples = Vec::new();
        while let Some(event) = run.events.recv().await {
            if let Event::Finished(sample) = event {
                samples.push(sample);
            }
        }
        samples
    })
}

#[test]
fn percentiles_use_the_nearest_rank() {
    let times: Vec<f64> = (1..=100).map(f64::from).collect();
    assert_eq!(percentile(&times, 0.50), 50.);
    assert_eq!(percentile(&times, 0.95), 95.);
    assert_eq!(percentile(&times, 0.99), 99.);
    assert_eq!(percentile(&[7.], 0.99), 7.);
    assert_eq!(percentile(&[], 0.5), 0.);
}

#[test]
fn a_report_counts_every_sample_once() {
    let samples: Vec<Sample> = (1..=100)
        .map(|n| match n % 10 {
            0 => sample(n, Outcome::Answered(500), 400.),
            5 => sample(n, Outcome::CouldNotConnect, 3.),
            _ => sample(n, Outcome::Answered(200), n as f64),
        })
        .collect();
    let report = Report::of(&sends(&samples), &samples, &PLAN, 10.);
    assert_eq!(report.summary.count, 100);
    assert_eq!(report.summary.failed, 20);
    assert!((report.summary.rate.unwrap() - 10.).abs() < 0.01);
    assert_eq!(report.moments.len(), 20);
    assert_eq!(
        report
            .moments
            .iter()
            .map(|moment| moment.sent)
            .sum::<usize>(),
        100
    );
    assert_eq!(
        report.bands.iter().map(|band| band.count).sum::<usize>(),
        90
    );
    assert_eq!(report.outcomes[0].outcome, Outcome::Answered(200));
    assert_eq!(
        report
            .outcomes
            .iter()
            .map(|group| group.count)
            .sum::<usize>(),
        100
    );
}

#[test]
fn an_unfinished_moment_is_left_out() {
    let samples: Vec<Sample> = (1..=12)
        .map(|n| sample(n, Outcome::Answered(200), 5.))
        .collect();
    let report = Report::of(&sends(&samples), &samples, &PLAN, 1.2);
    assert_eq!(report.moments.len(), 2);
    assert!(report.moments.iter().all(|moment| moment.sent == 5));
}

#[test]
fn unanswered_requests_still_count_as_sent() {
    let sent = [0., 0.1, 0.2, 0.3, 0.4];
    let report = Report::of(&sent, &[sample(1, Outcome::Answered(200), 5.)], &PLAN, 0.6);
    assert_eq!(report.summary.waiting, 4);
    assert_eq!(report.moments[0].sent, 5);
    assert!((report.summary.rate.unwrap() - 10.).abs() < 0.01);
}

#[test]
fn axes_end_on_a_round_number() {
    assert_eq!(axis_top(50.), 60.);
    assert_eq!(axis_top(254.), 320.);
    assert_eq!(axis_top(4.), 4.);
}

#[test]
fn identical_times_still_make_a_band() {
    let samples: Vec<Sample> = (1..=5)
        .map(|n| sample(n, Outcome::Answered(200), 5.))
        .collect();
    let bands = Report::of(&sends(&samples), &samples, &PLAN, 10.).bands;
    assert_eq!(bands.len(), 1);
    assert_eq!(bands[0].count, 5);
}

#[test]
fn rows_can_be_filtered_and_sorted() {
    let samples = [
        sample(1, Outcome::Answered(200), 30.),
        sample(2, Outcome::Answered(500), 10.),
        sample(3, Outcome::Answered(200), 90.),
    ];
    assert_eq!(rows(&samples, &Filter::default(), Sort::SLOWEST), [2, 0, 1]);
    let failed = Filter {
        outcome: Some(Outcome::Answered(500)),
        ..Default::default()
    };
    assert_eq!(rows(&samples, &failed, Sort::IN_ORDER), [1]);
    let slow = Filter {
        time: Some(Span {
            from: 30.,
            to: None,
        }),
        ..Default::default()
    };
    assert_eq!(rows(&samples, &slow, Sort::IN_ORDER), [0, 2]);
    let early = Filter {
        sent: Some(Span {
            from: 0.,
            to: Some(0.1),
        }),
        ..Default::default()
    };
    assert_eq!(rows(&samples, &early, Sort::IN_ORDER), [0]);
    let again = Sort::IN_ORDER.toggled(Column::Total).toggled(Column::Total);
    assert!(again.descending);
}

#[test]
fn the_asked_rate_is_the_sent_rate() {
    let server = MockServer::start();
    let plan = Plan {
        rate: 300,
        seconds: 2,
    };
    let samples = run(&server.url, plan);
    let report = Report::of(&sends(&samples), &samples, &plan, 2.);
    assert_eq!(samples.len(), 600);
    let rate = report.summary.rate.unwrap();
    assert!((285. ..315.).contains(&rate), "{rate}");
    assert!(
        samples
            .iter()
            .any(|sample| sample.outcome == Outcome::Answered(200) && sample.size == 11)
    );
}

#[test]
fn failures_keep_their_reason() {
    let plan = Plan {
        rate: 5,
        seconds: 1,
    };
    let refused = run("http://127.0.0.1:9", plan);
    assert_eq!(refused.len(), 5);
    assert!(
        refused
            .iter()
            .all(|sample| sample.outcome == Outcome::CouldNotConnect)
    );
    assert!(refused.iter().all(|sample| !sample.detail.is_empty()));
    let broken = run("not a url", plan);
    assert_eq!(broken.len(), 1);
    assert_eq!(broken[0].outcome, Outcome::NotSent);
}

#[test]
fn stopping_ends_the_run() {
    let server = MockServer::start();
    let mut run = start(
        HttpRequest::new("GET", &server.url),
        Plan {
            rate: 10,
            seconds: 30,
        },
    );
    let count = HttpClient::runtime().block_on(async {
        run.events.recv().await;
        run.stop.cancel();
        let mut count = 1;
        while run.events.recv().await.is_some() {
            count += 1;
        }
        count
    });
    assert!(count < 10);
}

#[test]
fn scrolling_down_moves_the_page_before_the_rows() {
    let page = Reach {
        above: 0.,
        below: 50.,
    };
    let rows = Reach {
        above: 0.,
        below: 1000.,
    };
    assert_eq!(
        share(-30., page, rows),
        Shares {
            page: -30.,
            inner: 0.
        }
    );
    assert_eq!(
        share(-80., page, rows),
        Shares {
            page: -50.,
            inner: -30.
        }
    );
}

#[test]
fn scrolling_up_moves_the_rows_before_the_page() {
    let page = Reach {
        above: 200.,
        below: 0.,
    };
    let rows = Reach {
        above: 40.,
        below: 900.,
    };
    assert_eq!(
        share(30., page, rows),
        Shares {
            page: 0.,
            inner: 30.
        }
    );
    assert_eq!(
        share(60., page, rows),
        Shares {
            page: 20.,
            inner: 40.
        }
    );
}

#[test]
fn the_agent_reads_totals_errors_and_single_requests() {
    let samples: Vec<Sample> = (1..=50)
        .map(|n| match n % 10 {
            0 => sample(n, Outcome::Answered(500), 400.),
            _ => sample(n, Outcome::Answered(200), n as f64),
        })
        .collect();
    let report = Report::of(&sends(&samples), &samples, &PLAN, 5.);
    let told = digest(&report, &PLAN, "finished");
    assert_eq!(told["state"], "finished");
    assert_eq!(told["finished_requests"], 50);
    assert_eq!(told["failed_percent"], 10.);
    assert_eq!(told["times_ms"]["slowest"], 400.);
    assert_eq!(told["results"][1]["result"], "500 Internal Server Error");

    let slowest = page(&samples, Pick::Slowest, 0);
    assert_eq!(slowest["requests"][0]["number"], 10);
    assert_eq!(slowest["next_offset"], 20);
    let failed = page(&samples, Pick::Failed, 0);
    assert_eq!(failed["total"], 5);
    assert!(failed["next_offset"].is_null());
    assert_eq!(page(&samples, Pick::InOrder, 40)["requests"][0]["number"], 41);
}

#[test]
fn a_plan_outside_the_limits_is_refused() {
    assert_eq!(Plan::checked(None, None), Ok(Plan::default()));
    assert!(Plan::checked(Some(501), None).is_err());
    assert!(Plan::checked(Some(0), None).is_err());
    assert!(Plan::checked(None, Some(31)).is_err());
}

fn endless_stream() -> String {
    use std::io::{BufRead, BufReader, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(stream) = stream else { break };
            std::thread::spawn(move || {
                let mut reader = BufReader::new(stream);
                loop {
                    let mut line = String::new();
                    if reader.read_line(&mut line).unwrap_or(0) == 0 || line.trim().is_empty() {
                        break;
                    }
                }
                let mut stream = reader.into_inner();
                let _ = stream.write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n",
                );
                for number in 0.. {
                    let sent = stream.write_all(format!("data: {number}\n\n").as_bytes());
                    if sent.is_err() || stream.flush().is_err() {
                        return;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(200));
                }
            });
        }
    });
    url
}

#[test]
fn an_endless_event_stream_counts_as_answered_at_its_first_event() {
    let url = endless_stream();
    let plan = Plan {
        rate: 20,
        seconds: 1,
    };
    let started = std::time::Instant::now();
    let samples = run(&url, plan);
    assert!(started.elapsed() < std::time::Duration::from_secs(4));
    assert_eq!(samples.len(), 20);
    assert!(samples.iter().all(|sample| sample.outcome == Outcome::Answered(200)));
    assert!(samples.iter().all(|sample| sample.size > 0));
}
