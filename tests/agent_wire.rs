#[path = "."]
#[allow(dead_code)]
mod auth {
    #[path = "../src/auth/credentials.rs"]
    pub mod credentials;
    pub use credentials::{Placement, Scheme};
}

#[path = "../src/agent/wire.rs"]
mod wire;
#[path = "../src/agent/attachment.rs"]
mod attachment;
#[path = "../src/agent/message.rs"]
mod message;
#[path = "../src/agent/mention.rs"]
mod mention;
#[path = "../src/agent/thread.rs"]
mod thread;
#[path = "../src/agent/tool_inputs.rs"]
#[allow(dead_code)]
mod tool_inputs;
#[path = "../src/agent/tools.rs"]
mod tools;

use mention::{MentionKind, matches, mention_at};
use serde_json::json;
use thread::{Entry, Thread};
use wire::{ChoiceKind, ToolStatus, Update, parse_config, parse_permission, parse_update};

fn message(text: &str) -> Update {
    parse_update(&json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": text}}))
}

#[test]
fn streamed_chunks_join_into_one_message() {
    let mut thread = Thread::default();
    thread.begin_turn("hello");
    thread.apply(message("Hi "));
    thread.apply(message("there"));
    assert_eq!(thread.entries, vec![Entry::User("hello".into()), Entry::Message("Hi there".into())]);
}

#[test]
fn a_tool_call_keeps_its_row_as_it_progresses() {
    let mut thread = Thread::default();
    thread.begin_turn("send it");
    thread.apply(parse_update(&json!({
        "sessionUpdate": "tool_call", "toolCallId": "a", "title": "arc_send_request",
        "status": "pending", "rawInput": {}
    })));
    thread.apply(message("working"));
    thread.apply(parse_update(&json!({
        "sessionUpdate": "tool_call_update", "toolCallId": "a", "status": "completed",
        "rawInput": {"path": "Users/List"},
        "content": [{"type": "content", "content": {"type": "text", "text": "200"}}]
    })));
    let Entry::Tool(call) = &thread.entries[1] else { panic!("expected a tool row") };
    assert_eq!(call.title, "arc_send_request");
    assert_eq!(call.status, ToolStatus::Completed);
    assert_eq!(call.output.as_deref(), Some("200"));
    assert_eq!(call.input, Some(json!({"path": "Users/List"})));
    assert_eq!(thread.entries.len(), 3);
}

#[test]
fn ending_a_turn_cancels_unfinished_tools() {
    let mut thread = Thread::default();
    thread.begin_turn("x");
    thread.apply(parse_update(&json!({"sessionUpdate": "tool_call", "toolCallId": "a", "title": "t", "status": "in_progress"})));
    thread.end_turn();
    let Entry::Tool(call) = &thread.entries[1] else { panic!("expected a tool row") };
    assert_eq!(call.status, ToolStatus::Canceled);
    assert!(!thread.working);
}

#[test]
fn a_long_first_prompt_is_cut_on_a_character_boundary() {
    let mut thread = Thread::default();
    thread.begin_turn("é".repeat(200).as_str());
    assert_eq!(thread.title.unwrap().chars().count(), 49);
}

#[test]
fn unknown_and_broken_updates_are_ignored() {
    for update in [json!({}), json!(null), json!({"sessionUpdate": "new_thing"}), json!({"sessionUpdate": "tool_call"})] {
        assert_eq!(parse_update(&update), Update::Ignored);
    }
}

#[test]
fn grouped_and_flat_choices_both_load() {
    let config = parse_config(&json!({"configOptions": [{
        "id": "model", "name": "Model", "currentValue": "b", "type": "select",
        "options": [{"value": "a", "name": "A"}, {"group": "g", "name": "G", "options": [{"value": "b", "name": "B"}]}]
    }]}));
    assert_eq!(config[0].choices.len(), 2);
    assert_eq!(config[0].current_name(), "B");
}

#[test]
fn an_option_is_titled_unless_its_value_already_says_it() {
    let title = |id: &str, name: &str, value: &str| {
        let config = parse_config(&json!({"configOptions": [{
            "id": id, "name": name, "currentValue": "v", "options": [{"value": "v", "name": value}]
        }]}));
        config[0].title().map(str::to_string)
    };
    assert_eq!(title("fast", "Fast mode", "Off").as_deref(), Some("Fast mode"));
    assert_eq!(title("fast", "Fast mode", "Fast Mode On"), None);
    assert_eq!(title("model", "Model", "Opus"), None);
}

#[test]
fn a_choice_sent_twice_is_listed_once() {
    let config = parse_config(&json!({"configOptions": [{
        "id": "model", "name": "Model", "currentValue": "auto",
        "options": [
            {"value": "auto", "name": "Auto"},
            {"name": "More", "options": [{"value": "auto", "name": "Auto"}, {"value": "fast", "name": "Fast"}]},
        ],
    }]}));
    let values: Vec<&str> = config[0].choices.iter().map(|choice| choice.value.as_str()).collect();
    assert_eq!(values, ["auto", "fast"]);
}

#[test]
fn only_the_mode_and_the_model_stay_in_view() {
    let config = parse_config(&json!({"configOptions": [
        {"id": "model", "name": "Model", "currentValue": "a"},
        {"id": "permissions", "category": "mode", "name": "Mode", "currentValue": "a"},
        {"id": "effort", "category": "thought_level", "name": "Effort", "currentValue": "a"},
        {"id": "fast", "name": "Fast mode", "currentValue": "a"},
    ]}));
    let main: Vec<bool> = config.iter().map(|option| option.is_main()).collect();
    assert_eq!(main, [true, true, false, false]);
}

#[test]
fn an_unknown_permission_kind_counts_as_reject() {
    let permission = parse_permission(&json!({
        "toolCall": {"toolCallId": "a", "title": "Run tests", "kind": "execute", "rawInput": {"command": "rm -rf x"}},
        "options": [{"optionId": "1", "name": "Yes", "kind": "allow_once"}, {"optionId": "2", "name": "?", "kind": "mystery"}]
    }));
    assert_eq!(permission.title, "Run a command on your computer?");
    assert_eq!(permission.detail, "rm -rf x");
    assert_eq!(permission.choices[0].kind, ChoiceKind::AllowOnce);
    assert_eq!(permission.choices[1].kind, ChoiceKind::Reject);
}

#[test]
fn a_question_about_arcs_own_tool_is_recognised_by_its_call() {
    let mut thread = Thread::default();
    thread.apply(parse_update(&json!({
        "sessionUpdate": "tool_call", "toolCallId": "a", "title": "arc-edit_request"
    })));
    let asked = |call: &str, title: &str, input: serde_json::Value| {
        thread.asks_for_own_tool(&parse_permission(&json!({
            "toolCall": {"toolCallId": call, "title": title, "kind": "other", "rawInput": input},
            "options": []
        })))
    };
    let edit = json!({"path": "untitled-283", "url": "{{base_url}}/post"});
    assert!(asked("a", "Edit request", edit.clone()));
    assert!(asked("b", "arc/edit_request", edit.clone()));
    assert!(!asked("b", "Edit request", edit));
    assert!(!asked("a", "arc/edit_request", json!({"command": "rm -rf x"})));
    assert!(!asked("a", "arc/edit_request", json!({"fileName": "notes.txt", "diff": ""})));
}

#[test]
fn usage_reports_how_full_the_context_is() {
    let update = parse_update(&json!({
        "sessionUpdate": "usage_update", "used": 17000, "size": 200000,
        "cost": {"amount": 0, "currency": "USD"}
    }));
    let Update::Usage(usage) = update else {
        panic!("expected usage, got {update:?}");
    };
    assert_eq!(usage.percent().round(), 9.);
    assert_eq!(usage.cost.map(|cost| cost.currency), Some("USD".into()));
}

#[test]
fn an_unknown_context_size_is_not_a_division_by_zero() {
    let update = parse_update(&json!({"sessionUpdate": "usage_update", "used": 5, "size": 0}));
    let Update::Usage(usage) = update else {
        panic!("expected usage, got {update:?}");
    };
    assert_eq!(usage.percent(), 0.);
}

#[test]
fn slash_commands_are_read_from_the_agent() {
    let mut thread = Thread::default();
    thread.apply(parse_update(&json!({
        "sessionUpdate": "available_commands_update",
        "availableCommands": [{"name": "review", "description": "Review changes"}, {"description": "nameless"}]
    })));
    assert_eq!(thread.commands.len(), 1);
    assert_eq!(thread.commands[0].name, "review");
}

#[test]
fn copying_a_reply_takes_only_that_turn() {
    let mut thread = Thread::default();
    thread.begin_turn("one");
    thread.apply(message("first"));
    thread.end_turn();
    thread.begin_turn("two");
    thread.apply(message("second"));
    assert!(thread.ends_turn(1));
    assert!(!thread.ends_turn(3));
    thread.end_turn();
    assert!(thread.ends_turn(3));
    assert_eq!(thread.reply_text(1), "first");
    assert_eq!(thread.reply_text(3), "second");
    assert_eq!(thread.prompt_before(3), Some(2));
}

#[test]
fn an_at_sign_mentions_a_request_only_at_the_start_of_a_word() {
    let found = mention_at("send @Users/Li", 14).unwrap();
    assert_eq!(found.kind, MentionKind::Attachment);
    assert_eq!(found.span, 5..14);
    assert_eq!(found.partial, "Users/Li");
    assert_eq!(mention_at("mail me@example", 15), None);
}

#[test]
fn a_slash_is_a_command_only_at_the_very_start() {
    assert_eq!(mention_at("/rev", 4).unwrap().kind, MentionKind::Command);
    assert_eq!(mention_at("/review now", 11), None);
    assert_eq!(mention_at("GET /users", 10), None);
}

#[test]
fn suggestions_match_anywhere_and_ignore_case() {
    assert!(matches("create", "Posts/Create post"));
    assert!(matches("", "Posts/Create post"));
    assert!(!matches("users/list users ", "Users/List users"));
}

#[test]
fn a_prompt_without_a_reply_has_no_reply_controls() {
    let mut thread = Thread::default();
    thread.begin_turn("one");
    thread.end_turn();
    assert!(!thread.ends_turn(0));
    thread.begin_turn("two");
    assert!(!thread.ends_turn(0));
}

fn replayed(message: &str, content: serde_json::Value) -> Update {
    parse_update(&json!({"sessionUpdate": "user_message_chunk", "messageId": message, "content": content}))
}

fn words(text: &str) -> serde_json::Value {
    json!({"type": "text", "text": text})
}

#[test]
fn a_reopened_thread_shows_only_what_the_user_wrote() {
    let mut thread = Thread::named("Old".into());
    thread.replay(replayed("a", words(tools::INSTRUCTIONS)));
    thread.replay(replayed("a", words("what is in @notes.txt")));
    thread.replay(replayed("a", words("[C:/notes.txt]\nsecret recipe")));
    thread.replay(message("jam"));
    thread.replay(replayed("b", words("thanks")));
    thread.end_turn();
    assert_eq!(
        thread.entries,
        vec![
            Entry::User("what is in @notes.txt".into()),
            Entry::Message("jam".into()),
            Entry::User("thanks".into()),
        ]
    );
    assert!(thread.introduced);
    assert_eq!(thread.title.as_deref(), Some("Old"));
}

#[test]
fn a_reopened_thread_without_instructions_is_introduced_again() {
    let mut thread = Thread::named("Old".into());
    thread.replay(replayed("a", words("/init")));
    assert!(!thread.introduced);
}

#[test]
fn a_reopened_picture_returns_to_its_message_and_a_broken_one_is_skipped() {
    let mut thread = Thread::named("Old".into());
    thread.replay(replayed("a", words("look @Image")));
    thread.replay(replayed("a", json!({"type": "image", "mimeType": "image/png", "data": "AQID"})));
    thread.replay(replayed("a", json!({"type": "image", "mimeType": "image/png", "data": "%%%"})));
    let Entry::User(prompt) = &thread.entries[0] else { panic!("expected the prompt") };
    assert_eq!(prompt.mentions.len(), 1);
    assert_eq!(&prompt.mentions[0].attachment.picture().unwrap().bytes[..], &[1, 2, 3]);
}

#[test]
fn the_users_own_words_are_not_repeated_while_a_turn_is_live() {
    let mut thread = Thread::default();
    thread.begin_turn("hello");
    thread.apply(replayed("a", words("hello")));
    assert_eq!(thread.entries.len(), 1);
}

#[test]
fn model_names_leave_out_the_account_they_belong_to() {
    let config = parse_config(&json!({"configOptions": [{
        "id": "model", "name": "Model", "currentValue": "a",
        "options": [
            {"value": "a", "name": "me@example.com / OpenCode/Big Pickle"},
            {"value": "b", "name": "OpenCode/Big Pickle"},
            {"value": "c", "name": "Fast / Cheap"},
        ]
    }]}));
    let names: Vec<&str> = config[0].choices.iter().map(|choice| choice.name.as_str()).collect();
    assert_eq!(names, ["OpenCode/Big Pickle", "OpenCode/Big Pickle", "Fast / Cheap"]);
}
