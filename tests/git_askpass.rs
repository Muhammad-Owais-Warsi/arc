#[path = "../src/git/askpass.rs"]
mod askpass;

use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;

use askpass::{Field, describe, environment, listen};

#[test]
fn reads_https_prompts() {
    assert_eq!(
        describe("Username for 'https://github.com': "),
        Field { label: "Username".into(), place: Some("github.com".into()), secret: false }
    );
    assert_eq!(
        describe("Password for 'https://me@github.com': "),
        Field { label: "Password".into(), place: Some("github.com".into()), secret: true }
    );
}

#[test]
fn reads_ssh_prompts() {
    let field = describe("Enter passphrase for key '/c/Users/me/.ssh/id_ed25519': ");
    assert!(field.secret);
    assert_eq!(field.label, "Enter passphrase");
    let host = describe("Are you sure you want to continue connecting (yes/no/[fingerprint])? ");
    assert!(!host.secret);
    assert_eq!(host.place, None);
}

fn variable(name: &str) -> String {
    environment().into_iter().find(|(key, _)| *key == name).map(|(_, value)| value).unwrap()
}

fn ask(token: &str, prompt: &str) -> (TcpStream, BufReader<TcpStream>) {
    let port = variable("ARC_ASKPASS_PORT");
    let mut stream = TcpStream::connect(format!("127.0.0.1:{port}")).unwrap();
    writeln!(stream, "{token}\n{prompt}").unwrap();
    let reader = BufReader::new(stream.try_clone().unwrap());
    (stream, reader)
}

#[test]
fn answers_only_with_the_token() {
    let questions = listen().expect("first listen starts the server");
    assert!(listen().is_none());
    assert_eq!(variable("SSH_ASKPASS_REQUIRE"), "force");
    let token = variable("ARC_ASKPASS_TOKEN");

    let (_stream, mut reader) = ask(&token, "Password for 'https://github.com': ");
    let question = questions.recv().unwrap();
    assert_eq!(question.prompt, "Password for 'https://github.com': ");
    question.answer(Some("hunter2".into()));
    let mut answer = String::new();
    reader.read_line(&mut answer).unwrap();
    assert_eq!(answer.trim_end(), "hunter2");

    let (_stream, mut reader) = ask(&token, "Username for 'https://github.com': ");
    questions.recv().unwrap().answer(None);
    let mut nothing = String::new();
    assert_eq!(reader.read_line(&mut nothing).unwrap(), 0);

    let (_stream, mut reader) = ask("wrong", "Username for 'https://github.com': ");
    let mut refused = String::new();
    assert_eq!(reader.read_line(&mut refused).unwrap(), 0);
    assert!(questions.try_recv().is_err());
}
