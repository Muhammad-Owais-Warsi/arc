#[path = "../src/file_panel/order.rs"]
mod order;

use order::natural;

fn sorted(names: &[&str]) -> Vec<String> {
    let mut names: Vec<String> = names.iter().map(|name| name.to_string()).collect();
    names.sort_by(|a, b| natural(a, b));
    names
}

#[test]
fn numbers_sort_by_value() {
    assert_eq!(
        sorted(&["Folder 10", "Folder 2", "Folder 1", "Folder 20"]),
        vec!["Folder 1", "Folder 2", "Folder 10", "Folder 20"]
    );
}

#[test]
fn case_does_not_split_names_apart() {
    assert_eq!(sorted(&["beta", "Alpha", "alpha 2"]), vec!["Alpha", "alpha 2", "beta"]);
}

#[test]
fn numbers_longer_than_any_integer_still_sort() {
    assert_eq!(
        sorted(&["v99999999999999999999999", "v100000000000000000000000"]),
        vec!["v99999999999999999999999", "v100000000000000000000000"]
    );
}

#[test]
fn leading_zeros_count_as_the_same_number() {
    assert_eq!(sorted(&["file 010", "file 9"]), vec!["file 9", "file 010"]);
}

#[test]
fn a_shorter_name_comes_first() {
    assert_eq!(sorted(&["Users list", "Users"]), vec!["Users", "Users list"]);
}

#[test]
fn equal_names_ignoring_case_still_have_a_fixed_order() {
    assert_eq!(sorted(&["a", "A"]), vec!["A", "a"]);
}
