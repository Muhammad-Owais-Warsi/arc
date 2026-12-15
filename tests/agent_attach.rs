#[path = "../src/agent/attachment.rs"]
mod attachment;
#[path = "../src/agent/message.rs"]
mod message;

use std::path::PathBuf;

use attachment::{Attachment, Source};
use gpui_kit::{Image, ImageFormat};
use message::{Mentioned, Message, Piece};

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("arc-attach-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

fn as_is(text: &str) -> String {
    text.to_string()
}

fn encoded(width: u32, height: u32, format: image::ImageFormat) -> Vec<u8> {
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgb8(width, height)
        .write_to(&mut bytes, format)
        .unwrap();
    bytes.into_inner()
}

fn mentioning(text: &str, attachment: Attachment) -> Message {
    let mention = attachment.mention();
    let start = text.find(&mention).unwrap();
    let span = start..start + mention.len();
    Message::new(text, vec![Mentioned { span, attachment }])
}

#[test]
fn a_text_file_is_sent_with_its_secrets_masked() {
    let path = folder("text").join("notes.txt");
    std::fs::write(&path, "key is sk_live").unwrap();
    let message = mentioning("read @notes.txt", Attachment::from_path(&path).unwrap());
    let blocks = message
        .blocks(|text| text.replace("sk_live", "{{token}}"))
        .unwrap();
    assert_eq!(blocks[0]["text"], "read @notes.txt");
    assert_eq!(blocks[1]["type"], "resource");
    assert_eq!(blocks[1]["resource"]["text"], "key is {{token}}");
    assert!(blocks[1]["resource"]["uri"].as_str().unwrap().starts_with("file:///"));
}

#[test]
fn folders_and_binary_files_are_sent_as_links() {
    let folder = folder("links");
    let binary = folder.join("data.bin");
    std::fs::write(&binary, [0xff, 0xfe, 0x00]).unwrap();
    for path in [&folder, &binary] {
        let block = Attachment::from_path(path).unwrap().block(&as_is).unwrap().unwrap();
        assert_eq!(block["type"], "resource_link");
    }
}

#[test]
fn a_file_removed_before_sending_is_reported() {
    let path = folder("gone").join("gone.txt");
    std::fs::write(&path, "x").unwrap();
    let attachment = Attachment::from_path(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    assert!(attachment.block(&as_is).unwrap_err().contains("gone.txt"));
}

#[test]
fn saved_requests_stay_as_names_for_arc_to_look_up() {
    let message = mentioning("send @Posts/Create post", Attachment::saved("Posts/Create post", true));
    assert_eq!(message.mentions[0].attachment.name, "Create post");
    assert_eq!(message.blocks(as_is).unwrap().len(), 1);
}

#[test]
fn a_pasted_bitmap_becomes_a_png() {
    let bitmap = Image::from_bytes(ImageFormat::Bmp, encoded(8, 8, image::ImageFormat::Bmp));
    let block = Attachment::from_image(bitmap).unwrap().block(&as_is).unwrap().unwrap();
    assert_eq!(block["type"], "image");
    assert_eq!(block["mimeType"], "image/png");
}

#[test]
fn a_huge_bitmap_is_shrunk() {
    let bitmap = Image::from_bytes(ImageFormat::Bmp, encoded(4000, 1000, image::ImageFormat::Bmp));
    let attachment = Attachment::from_image(bitmap).unwrap();
    let Source::Picture(picture) = attachment.source else {
        panic!("expected a picture");
    };
    assert_eq!(image::load_from_memory(&picture.bytes).unwrap().width(), 2000);
}

#[test]
fn a_broken_image_is_refused() {
    assert!(Attachment::from_image(Image::from_bytes(ImageFormat::Bmp, vec![1, 2, 3])).is_err());
}

#[test]
fn mentions_keep_their_place_when_text_is_trimmed_and_joined() {
    let first = mentioning("  see @open/Health  ", Attachment::saved("open/Health", true));
    assert_eq!(&first.text[first.mentions[0].span.clone()], "@open/Health");
    let second = mentioning("and @Users", Attachment::saved("Users", false));
    let joined = first.followed_by(second);
    let shown: Vec<&str> = joined
        .mentions
        .iter()
        .map(|mentioned| &joined.text[mentioned.span.clone()])
        .collect();
    assert_eq!(shown, ["@open/Health", "@Users"]);
}

#[test]
fn a_sent_message_is_split_into_text_and_badges() {
    let orders = Attachment::saved("Orders/List orders", true);
    let message = mentioning("hello\n\nfix @Orders/List orders now", orders.clone());
    assert_eq!(
        message.lines(),
        vec![
            vec![Piece::Text("hello")],
            vec![],
            vec![Piece::Text("fix "), Piece::Mention(&orders), Piece::Text(" now")],
        ]
    );
}

#[test]
fn a_reopened_message_gets_its_badges_back() {
    let folder = Attachment::saved("Orders", false);
    let orders = Attachment::saved("Orders/List orders", true);
    let mut message = Message::from("me@Orders @Orders/List orders, @Orders and @Orders2");
    message.recognise(&[folder.clone(), orders.clone()]);
    message.recognise(&[folder.clone(), orders.clone()]);
    let found: Vec<_> = message.mentions.iter().map(|mentioned| (mentioned.span.start, &mentioned.attachment)).collect();
    assert_eq!(found, [(10, &orders), (31, &folder)]);
}
