#[path = "../src/file_panel/moving.rs"]
mod moving;

use moving::{Refusal, destination, disk_name, moved_path, refusal, renamed_path};
use std::path::{Path, PathBuf};

#[test]
fn an_item_lands_inside_the_folder_with_its_own_name() {
    assert_eq!(
        destination(Path::new("/w/Users/get.json"), Path::new("/w/Posts")),
        PathBuf::from("/w/Posts/get.json")
    );
}

#[test]
fn a_folder_cannot_go_inside_itself_or_its_own_folders() {
    assert_eq!(
        refusal(Path::new("/w/Users"), Path::new("/w/Users")),
        Some(Refusal::IntoItself)
    );
    assert_eq!(
        refusal(Path::new("/w/Users"), Path::new("/w/Users/Admins")),
        Some(Refusal::IntoItself)
    );
}

#[test]
fn a_folder_with_a_similar_name_is_not_inside() {
    assert_eq!(refusal(Path::new("/w/Users"), Path::new("/w/UsersOld")), None);
}

#[test]
fn moving_into_the_folder_it_is_already_in_does_nothing() {
    assert_eq!(
        refusal(Path::new("/w/Users/get.json"), Path::new("/w/Users")),
        Some(Refusal::AlreadyThere)
    );
}

#[test]
fn everything_inside_a_moved_folder_follows_it() {
    let from = Path::new("/w/Users");
    let to = Path::new("/w/Posts/Users");
    assert_eq!(moved_path(from, from, to), Some(to.to_path_buf()));
    assert_eq!(
        moved_path(Path::new("/w/Users/Admins/list.json"), from, to),
        Some(PathBuf::from("/w/Posts/Users/Admins/list.json"))
    );
    assert_eq!(moved_path(Path::new("/w/UsersOld/a.json"), from, to), None);
}

#[test]
fn renaming_keeps_the_item_in_its_folder() {
    assert_eq!(
        renamed_path(Path::new("/w/Users/get.json"), "list.json"),
        PathBuf::from("/w/Users/list.json")
    );
}

#[test]
fn request_names_get_one_json_suffix_and_folders_stay_as_typed() {
    assert_eq!(disk_name("list", true), ("list".into(), "list.json".into()));
    assert_eq!(disk_name("list.json", true), ("list".into(), "list.json".into()));
    assert_eq!(disk_name("v1.2", false), ("v1.2".into(), "v1.2".into()));
}
