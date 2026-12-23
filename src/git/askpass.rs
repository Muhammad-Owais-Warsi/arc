use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::OnceLock;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

const PORT_VARIABLE: &str = "ARC_ASKPASS_PORT";
const TOKEN_VARIABLE: &str = "ARC_ASKPASS_TOKEN";
const PATIENCE: Duration = Duration::from_secs(300);

static LISTENING: OnceLock<Listening> = OnceLock::new();

struct Listening {
    port: u16,
    token: String,
    program: String,
}

pub struct Question {
    pub prompt: String,
    reply: Sender<Option<String>>,
}

impl Question {
    pub fn answer(self, answer: Option<String>) {
        let _ = self.reply.send(answer);
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Field {
    pub label: String,
    pub place: Option<String>,
    pub secret: bool,
}

pub fn listen() -> Option<Receiver<Question>> {
    if LISTENING.get().is_some() {
        return None;
    }
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).ok()?;
    let port = listener.local_addr().ok()?.port();
    let token = fresh_token()?;
    let program = std::env::current_exe().ok()?.to_string_lossy().into_owned();
    LISTENING.set(Listening { port, token: token.clone(), program }).ok()?;
    let (questions, received) = channel();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let questions = questions.clone();
            let token = token.clone();
            std::thread::spawn(move || serve(stream, &token, &questions));
        }
    });
    Some(received)
}

pub fn environment() -> Vec<(&'static str, String)> {
    let Some(listening) = LISTENING.get() else {
        return Vec::new();
    };
    vec![
        ("GIT_ASKPASS", listening.program.clone()),
        ("SSH_ASKPASS", listening.program.clone()),
        ("SSH_ASKPASS_REQUIRE", "force".into()),
        (PORT_VARIABLE, listening.port.to_string()),
        (TOKEN_VARIABLE, listening.token.clone()),
    ]
}

pub fn answer_for_git() -> bool {
    let (Ok(port), Ok(token)) = (std::env::var(PORT_VARIABLE), std::env::var(TOKEN_VARIABLE)) else {
        return false;
    };
    let prompt = std::env::args().nth(1).unwrap_or_default();
    let answer = port.parse::<u16>().ok().and_then(|port| ask_running_arc(port, &token, &prompt));
    match answer {
        Some(answer) => println!("{answer}"),
        None => std::process::exit(1),
    }
    true
}

pub fn describe(prompt: &str) -> Field {
    let prompt = prompt.trim().trim_end_matches(':').trim();
    let lower = prompt.to_lowercase();
    let secret = ["password", "passphrase", "token", "pin"].iter().any(|word| lower.contains(word));
    let place = prompt.split('\'').nth(1).filter(|place| !place.is_empty()).map(clean_place);
    let label = match place {
        Some(_) => prompt.split(" for ").next().unwrap_or(prompt).trim().to_string(),
        None => prompt.to_string(),
    };
    Field { label, place, secret }
}

fn clean_place(place: &str) -> String {
    let without_scheme = place.split_once("://").map_or(place, |(_, rest)| rest);
    let host = without_scheme.rsplit('@').next().unwrap_or(without_scheme);
    host.trim_end_matches('/').to_string()
}

fn serve(stream: TcpStream, token: &str, questions: &Sender<Question>) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let Ok(reader) = stream.try_clone() else {
        return;
    };
    let mut lines = BufReader::new(reader).lines();
    let (Some(Ok(offered)), Some(Ok(prompt))) = (lines.next(), lines.next()) else {
        return;
    };
    if offered != token {
        return;
    }
    let (reply, replied) = channel();
    if questions.send(Question { prompt, reply }).is_err() {
        return;
    }
    if let Ok(Some(answer)) = replied.recv_timeout(PATIENCE) {
        let mut stream = stream;
        let _ = writeln!(stream, "{answer}");
    }
}

fn ask_running_arc(port: u16, token: &str, prompt: &str) -> Option<String> {
    let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).ok()?;
    writeln!(stream, "{token}\n{}", prompt.replace(['\r', '\n'], " ")).ok()?;
    let mut answer = String::new();
    let read = BufReader::new(stream).read_line(&mut answer).ok()?;
    (read > 0).then(|| answer.trim_end_matches(['\r', '\n']).to_string())
}

fn fresh_token() -> Option<String> {
    let mut bytes = [0u8; 24];
    getrandom::fill(&mut bytes).ok()?;
    Some(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}
