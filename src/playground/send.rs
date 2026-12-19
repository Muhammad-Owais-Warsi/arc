use gpui_kit::*;

use crate::http::{
    HttpClient, HttpRequest, RequestStats, Response, ResponseBody, ResponseHeaders, StreamNews,
};

use super::model::{RequestPlayground, RequestPlaygroundEvent, Sending};

impl RequestPlayground {
    pub fn send_request(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let mut request = HttpRequest::from_file_content(&self.sent_content(cx));
        request.cookies = crate::fs::workspace::cookie_jar();
        let response_panel = self.response_panel();

        response_panel.update(cx, |panel, cx| panel.open(cx));
        cx.emit(RequestPlaygroundEvent::ResponsePanelOpened);

        let limit = self.take_stream_limit();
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
            let result = answer
                .await
                .map_err(|_| anyhow::anyhow!("Request cancelled"))
                .and_then(|result| result);
            let _ = this.update_in(cx, |page, window, cx| {
                let response = result.unwrap_or_else(failed);
                rp.update(cx, |panel, cx| panel.set_response(response, window, cx));
                page.clear_pending();
                page.settle();
                cx.notify();
            });
        })
        .detach();
    }
}

fn failed(err: anyhow::Error) -> Response {
    Response {
        status_code: 0,
        status_text: "Error".to_string(),
        headers: ResponseHeaders {
            headers: vec![],
            response_size: 0,
        },
        body: ResponseBody {
            body: format!("Error: {err}"),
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
        duration: std::time::Duration::ZERO,
    }
}

impl Drop for RequestPlayground {
    fn drop(&mut self) {
        self.cancel_pending();
    }
}
