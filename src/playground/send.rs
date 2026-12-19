use gpui_kit::*;

use crate::http::{HttpClient, HttpRequest, RequestStats, Response, ResponseBody, ResponseHeaders};

use super::model::{RequestPlayground, RequestPlaygroundEvent};

impl RequestPlayground {
    pub fn send_request(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let request = HttpRequest::from_file_content(&self.current_content(cx));
        let response_panel = self.response_panel();

        response_panel.update(cx, |panel, cx| panel.open(cx));
        cx.emit(RequestPlaygroundEvent::ResponsePanelOpened);

        let pending = HttpClient::global().send(&request);
        self.set_pending(pending.cancel_handle());

        let rp = response_panel;
        cx.spawn(async move |this, cx| {
            let result = pending.wait().await;
            let _ = this.update_in(cx, |_this, window, cx| {
                match result {
                    Ok(response) => {
                        rp.update(cx, |p, cx| {
                            p.set_response(response, window, cx);
                        });
                    }
                    Err(err) => {
                        rp.update(cx, |p, cx| {
                            p.set_response(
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
                                },
                                window,
                                cx,
                            );
                        });
                    }
                }
                _this.clear_pending();
                _this.settle();
                cx.notify();
            });
        })
        .detach();
    }
}

impl Drop for RequestPlayground {
    fn drop(&mut self) {
        self.cancel_pending();
    }
}
