use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::mpsc;
use std::thread;

pub struct Received {
    pub method: String,
    pub target: String,
    pub headers: HashMap<String, String>,
    pub body: Vec<u8>,
}

impl Received {
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).to_string()
    }

    pub fn header(&self, name: &str) -> String {
        self.headers
            .get(&name.to_ascii_lowercase())
            .cloned()
            .unwrap_or_default()
    }

    pub fn query(&self) -> String {
        self.target.split_once('?').map(|(_, q)| q).unwrap_or("").to_string()
    }
}

pub struct MockServer {
    pub url: String,
    received: mpsc::Receiver<Received>,
}

impl MockServer {
    pub fn start() -> Self {
        Self::start_with_reply("application/json", b"{\"ok\":true}".to_vec())
    }

    pub fn start_with_reply(content_type: &str, payload: Vec<u8>) -> Self {
        let content_type = content_type.to_string();
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock server");
        let url = format!("http://{}", listener.local_addr().unwrap());
        let (tx, received) = mpsc::channel();

        thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { break };
                let mut reader = BufReader::new(stream);

                let mut request_line = String::new();
                if reader.read_line(&mut request_line).is_err() {
                    continue;
                }
                let mut parts = request_line.split_whitespace();
                let method = parts.next().unwrap_or("").to_string();
                let target = parts.next().unwrap_or("").to_string();

                let mut headers = HashMap::new();
                loop {
                    let mut line = String::new();
                    if reader.read_line(&mut line).unwrap_or(0) == 0 {
                        break;
                    }
                    if line == "\r\n" || line == "\n" {
                        break;
                    }
                    if let Some((name, value)) = line.split_once(':') {
                        headers.insert(
                            name.trim().to_ascii_lowercase(),
                            value.trim().to_string(),
                        );
                    }
                }

                let length: usize = headers
                    .get("content-length")
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0);
                let mut body = vec![0u8; length];
                if length > 0 && reader.read_exact(&mut body).is_err() {
                    body.clear();
                }

                let mut stream = reader.into_inner();
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    payload.len()
                );
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(&payload);
                let _ = stream.flush();
                let _ = stream.shutdown(std::net::Shutdown::Write);

                if tx
                    .send(Received {
                        method,
                        target,
                        headers,
                        body,
                    })
                    .is_err()
                {
                    break;
                }
            }
        });

        Self { url, received }
    }

    pub fn next_request(&self) -> Received {
        self.received
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("mock server received no request")
    }
}
