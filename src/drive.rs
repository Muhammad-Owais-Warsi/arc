use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::mpsc;

use gpui_kit::*;

type Command = (String, mpsc::Sender<String>);

pub fn start(cx: &mut App) {
    let Some(port) = std::env::var("ARC_DRIVE_PORT").ok().and_then(|port| port.parse::<u16>().ok()) else {
        return;
    };
    let listener = match TcpListener::bind(("127.0.0.1", port)) {
        Ok(listener) => listener,
        Err(err) => return eprintln!("[drive] can't listen on {port}: {err}"),
    };
    eprintln!("[drive] listening on {port}");
    let (commands, mut incoming) = tokio::sync::mpsc::unbounded_channel::<Command>();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let Ok(mut writer) = stream.try_clone() else {
                continue;
            };
            for line in BufReader::new(stream).lines().map_while(Result::ok) {
                let (reply, answer) = mpsc::channel();
                if commands.send((line, reply)).is_err() {
                    return;
                }
                let _ = writeln!(writer, "{}", answer.recv().unwrap_or_default());
            }
        }
    });
    cx.spawn(async move |cx| {
        while let Some((line, reply)) = incoming.recv().await {
            let answer = cx
                .update(|cx| {
                    let window = cx.active_window().or_else(|| cx.windows().first().copied());
                    match window {
                        Some(window) => window
                            .update(cx, |_, window, cx| run(&line, window, cx))
                            .unwrap_or_else(|err| err.to_string()),
                        None => "no window".to_string(),
                    }
                });
            let _ = reply.send(answer);
        }
    })
    .detach();
}

fn run(line: &str, window: &mut Window, cx: &mut App) -> String {
    let (verb, rest) = line.split_once(' ').unwrap_or((line, ""));
    let numbers: Vec<f32> = rest.split_whitespace().filter_map(|n| n.parse().ok()).collect();
    let at = |ix: usize| numbers.get(ix).copied().unwrap_or_default();
    let answer = match verb {
        "scale" => return window.scale_factor().to_string(),
        "action" => match cx.build_action(rest.trim(), None) {
            Ok(action) => {
                window.dispatch_action(action, cx);
                "ok".to_string()
            }
            Err(err) => err.to_string(),
        },
        "move" => {
            pointer(window, cx, at(0), at(1), 0);
            "ok".to_string()
        }
        "click" => {
            pointer(window, cx, at(0), at(1), 1);
            "ok".to_string()
        }
        "dblclick" => {
            pointer(window, cx, at(0), at(1), 1);
            pointer(window, cx, at(0), at(1), 2);
            "ok".to_string()
        }
        "hold" => {
            let from = point(px(at(0)), px(at(1)));
            window.dispatch_event(
                PlatformInput::MouseDown(MouseDownEvent {
                    button: MouseButton::Left,
                    position: from,
                    modifiers: Modifiers::default(),
                    click_count: 1,
                    first_mouse: false,
                }),
                cx,
            );
            "ok".to_string()
        }
        "drag" => {
            window.dispatch_event(
                PlatformInput::MouseMove(MouseMoveEvent {
                    position: point(px(at(0)), px(at(1))),
                    pressed_button: Some(MouseButton::Left),
                    modifiers: Modifiers::default(),
                }),
                cx,
            );
            "ok".to_string()
        }
        "release" => {
            window.dispatch_event(
                PlatformInput::MouseUp(MouseUpEvent {
                    button: MouseButton::Left,
                    position: point(px(at(0)), px(at(1))),
                    modifiers: Modifiers::default(),
                    click_count: 1,
                }),
                cx,
            );
            "ok".to_string()
        }
        "rclick" => {
            press(window, cx, point(px(at(0)), px(at(1))), MouseButton::Right, 1);
            "ok".to_string()
        }
        "scroll" => {
            window.dispatch_event(
                PlatformInput::Scroll(ScrollEvent {
                    position: point(px(at(0)), px(at(1))),
                    delta: ScrollDelta::Pixels(point(px(0.), px(at(2)))),
                    ..Default::default()
                }),
                cx,
            );
            "ok".to_string()
        }
        "key" => match Keystroke::parse(Box::leak(rest.trim().to_string().into_boxed_str())) {
            Ok(keystroke) => {
                window.dispatch_keystroke(keystroke, cx);
                "ok".to_string()
            }
            Err(err) => err.to_string(),
        },
        "type" => {
            for typed in rest.chars() {
                let key = match typed {
                    ' ' => "space".to_string(),
                    other => other.to_lowercase().to_string(),
                };
                let keystroke = Keystroke {
                    modifiers: Modifiers {
                        shift: typed.is_uppercase(),
                        ..Default::default()
                    },
                    key,
                    key_char: Some(typed.to_string()),
                };
                window.dispatch_keystroke(keystroke, cx);
            }
            "ok".to_string()
        }
        "drop" => {
            let mut parts = rest.splitn(3, ' ');
            let (x, y) = (parts.next(), parts.next());
            let position = point(
                px(x.and_then(|x| x.parse().ok()).unwrap_or_default()),
                px(y.and_then(|y| y.parse().ok()).unwrap_or_default()),
            );
            let paths = ExternalPaths(parts.next().map(std::path::PathBuf::from).into_iter().collect());
            window.dispatch_event(PlatformInput::FileDrop(FileDropEvent::Entered { position, paths }), cx);
            window.dispatch_event(PlatformInput::FileDrop(FileDropEvent::Submit { position }), cx);
            "ok".to_string()
        }
        other => format!("unknown command {other}"),
    };
    window.refresh();
    answer
}

fn pointer(window: &mut Window, cx: &mut App, x: f32, y: f32, clicks: usize) {
    let position = point(px(x), px(y));
    window.dispatch_event(
        PlatformInput::MouseMove(MouseMoveEvent {
            position,
            pressed_button: None,
            modifiers: Modifiers::default(),
        }),
        cx,
    );
    if clicks > 0 {
        press(window, cx, position, MouseButton::Left, clicks);
    }
}

fn press(window: &mut Window, cx: &mut App, position: Point<Pixels>, button: MouseButton, click_count: usize) {
    window.dispatch_event(
        PlatformInput::MouseDown(MouseDownEvent {
            button,
            position,
            modifiers: Modifiers::default(),
            click_count,
            first_mouse: false,
        }),
        cx,
    );
    window.dispatch_event(
        PlatformInput::MouseUp(MouseUpEvent {
            button,
            position,
            modifiers: Modifiers::default(),
            click_count,
        }),
        cx,
    );
}
