use std::sync::Arc;
use std::time::Duration;

use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};
use tokio::task::JoinSet;
use tokio::time::{Instant, sleep_until, timeout};
use tokio_util::sync::CancellationToken;

use super::report::Plan;
use super::sample::{Outcome, Sample};
use crate::http::client::HttpClient;
use crate::http::request::HttpRequest;
use crate::http::sse::{self, SseParser};

const REQUEST_LIMIT: Duration = Duration::from_secs(5);
const KEPT_DETAIL: usize = 4096;

pub enum Event {
    Sent(f64),
    Finished(Sample),
}

pub struct Run {
    pub stop: CancellationToken,
    pub events: UnboundedReceiver<Event>,
}

pub fn start(request: HttpRequest, plan: Plan) -> Run {
    let stop = CancellationToken::new();
    let (sender, events) = mpsc::unbounded_channel();
    let stopped = stop.clone();
    HttpClient::runtime().spawn(async move {
        tokio::select! {
            _ = stopped.cancelled() => {}
            _ = send_all(request, plan, sender) => {}
        }
    });
    Run { stop, events }
}

async fn send_all(request: HttpRequest, plan: Plan, events: UnboundedSender<Event>) {
    let mut request = request;
    request.settings.save_cookies = false;
    let client = HttpClient::for_request(&request);
    let prepared = match client.build_request(&request).await {
        Ok(prepared) => prepared,
        Err(err) => {
            let _ = events.send(Event::Finished(unanswered(
                Outcome::NotSent,
                err.to_string(),
            )));
            return;
        }
    };
    let request = Arc::new(request);
    let started = Instant::now();
    let mut sending = JoinSet::new();
    for number in 0..plan.total() {
        let due = started + Duration::from_secs_f64(number as f64 / plan.rate as f64);
        if due > Instant::now() {
            sleep_until(due).await;
        }
        let (copy, request, events) = (prepared.try_clone(), request.clone(), events.clone());
        sending.spawn(async move {
            let sent_at = started.elapsed().as_secs_f64();
            let _ = events.send(Event::Sent(sent_at));
            let prepared = match copy {
                Some(copy) => Ok(copy),
                None => client.build_request(&request).await,
            };
            let sample = match prepared {
                Ok(prepared) => measure(client, prepared).await,
                Err(err) => unanswered(Outcome::NotSent, err.to_string()),
            };
            let _ = events.send(Event::Finished(Sample {
                number: number + 1,
                sent_at,
                ..sample
            }));
        });
        while sending.try_join_next().is_some() {}
    }
    while sending.join_next().await.is_some() {}
}

async fn measure(client: &HttpClient, request: reqwest::Request) -> Sample {
    let started = Instant::now();
    match timeout(REQUEST_LIMIT, exchange(client, request)).await {
        Ok(Ok(sample)) => sample,
        Ok(Err(err)) => Sample {
            wait_ms: milliseconds(started.elapsed()),
            ..unanswered(reason_for(&err), explain(err))
        },
        Err(_) => Sample {
            wait_ms: milliseconds(REQUEST_LIMIT),
            ..unanswered(
                Outcome::TimedOut,
                format!(
                    "No complete response, or first event of a stream, within {} seconds",
                    REQUEST_LIMIT.as_secs()
                ),
            )
        },
    }
}

async fn exchange(client: &HttpClient, request: reqwest::Request) -> reqwest::Result<Sample> {
    let started = Instant::now();
    let response = client.execute(request).await?;
    let waited = started.elapsed();
    let outcome = Outcome::Answered(response.status().as_u16());
    let streamed = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(sse::is_stream);
    let body = match streamed && outcome.is_success() {
        true => until_first_event(response).await?,
        false => response.bytes().await?.to_vec(),
    };
    let detail = match outcome.is_success() {
        true => String::new(),
        false => String::from_utf8_lossy(&body[..body.len().min(KEPT_DETAIL)]).into_owned(),
    };
    Ok(Sample {
        number: 0,
        sent_at: 0.,
        outcome,
        wait_ms: milliseconds(waited),
        download_ms: milliseconds(started.elapsed() - waited),
        size: body.len(),
        detail,
    })
}

async fn until_first_event(mut response: reqwest::Response) -> reqwest::Result<Vec<u8>> {
    let mut parser = SseParser::default();
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        body.extend_from_slice(&chunk);
        if !parser.feed(&chunk, Duration::ZERO).is_empty() {
            break;
        }
    }
    Ok(body)
}

fn unanswered(outcome: Outcome, detail: String) -> Sample {
    Sample {
        number: 1,
        sent_at: 0.,
        outcome,
        wait_ms: 0.,
        download_ms: 0.,
        size: 0,
        detail,
    }
}

fn reason_for(err: &reqwest::Error) -> Outcome {
    match err {
        err if err.is_timeout() => Outcome::TimedOut,
        err if err.is_connect() => Outcome::CouldNotConnect,
        err if err.is_builder() => Outcome::NotSent,
        _ => Outcome::ConnectionLost,
    }
}

fn explain(err: reqwest::Error) -> String {
    let err = err.without_url();
    let mut reasons = vec![err.to_string()];
    let mut cause = std::error::Error::source(&err);
    while let Some(deeper) = cause {
        reasons.push(deeper.to_string());
        cause = deeper.source();
    }
    reasons.dedup();
    reasons.join("\n")
}

fn milliseconds(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.
}
