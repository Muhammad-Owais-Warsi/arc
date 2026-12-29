use gpui_kit::*;

use crate::http::failure::Failure;
use crate::http::{
    HttpClient, RequestStats, Response, ResponseBody, ResponseHeaders, StreamNews,
};

use super::model::{RequestPlayground, RequestPlaygroundEvent, Sending};

impl RequestPlayground {
    pub fn send_request(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let path = self.path().map(std::path::PathBuf::from);
        let mut request = crate::fs::variables::request_for(&self.sent_content(cx), path.as_deref());
        request.cookies = crate::fs::workspace::cookie_jar();
        let response_panel = self.response_panel();

        response_panel.update(cx, |panel, cx| panel.open(cx));
        cx.emit(RequestPlaygroundEvent::ResponsePanelOpened);

        let limit = self.take_stream_limit();
        let timeout = request.settings.timeout();
        let started = std::time::Instant::now();
        let pending = HttpClient::for_request(&request).send(&request, limit);
        self.set_pending(Sending {
            abort: pending.cancel_handle(),
            stop: pending.stopper(),
            streaming: false,
        });
        let (answer, mut news) = pending.split();

        let rp = response_panel.clone();
        cx.spawn(async move |this, cx| {
            while let Some(heard) = news.recv().await {
                let rp = rp.clone();
                let updated = this.update(cx, |page, cx| match heard {
                    StreamNews::Opened {
                        status_code,
                        status_text,
                    } => {
                        page.mark_streaming();
                        rp.update(cx, |panel, cx| panel.stream_opened(status_code, status_text, cx));
                        cx.notify();
                    }
                    StreamNews::Events(events) => {
                        rp.update(cx, |panel, cx| panel.add_events(events, cx));
                    }
                });
                if updated.is_err() {
                    break;
                }
            }
        })
        .detach();

        let rp = response_panel;
        cx.spawn(async move |this, cx| {
            let result = answer.await;
            let took = started.elapsed();
            let _ = this.update_in(cx, |page, window, cx| {
                let response = match result {
                    Ok(Ok(response)) => response,
                    Ok(Err(err)) => failed(Failure::of(&err), Some(&err), timeout, took),
                    Err(_) => failed(Failure::Cancelled, None, timeout, took),
                };
                rp.update(cx, |panel, cx| {
                    panel.set_response(response, window, cx);
                    panel.record(cx);
                });
                page.clear_pending();
                page.settle();
                cx.notify();
            });
        })
        .detach();
    }
}

fn failed(failure: Failure, err: Option<&anyhow::Error>, timeout: Option<std::time::Duration>, took: std::time::Duration) -> Response {
    Response {
        status_code: 0,
        status_text: failure.label().to_string(),
        headers: ResponseHeaders {
            headers: vec![],
            response_size: 0,
        },
        body: ResponseBody {
            body: failure.message(err, timeout),
            response_size: 0,
            content_type: "text/plain".to_string(),
            raw: None,
        },
        cookies: vec![],
        request: RequestStats {
            header_size: 0,
            body_size: 0,
            size: 0,
        },
        response_size: 0,
        duration: took,
    }
}

impl Drop for RequestPlayground {
    fn drop(&mut self) {
        self.cancel_pending();
    }
}
