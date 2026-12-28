#[path = "."]
mod fs {
    #[path = "../src/fs/variable.rs"]
    pub mod variable;
    #[path = "../src/fs/scope.rs"]
    pub mod scope;
}

use fs::scope::{Layer, Place, Scope};
use fs::variable::Variable;

fn shop_layers() -> Vec<Layer> {
    vec![
        Layer::new(Place::Request, vec![]),
        Layer::new(
            Place::Folder("Users".into()),
            vec![Variable::new("userId", "42")],
        ),
        Layer::new(
            Place::Folder("Shop".into()),
            vec![
                Variable::new("apiVersion", "v2"),
                Variable::new("userId", "1").tagged("Local"),
                Variable::new("userId", "500").tagged("Prod"),
                Variable::new("host", "shop.local").tagged("Local"),
            ],
        ),
        Layer::new(
            Place::Workspace,
            vec![
                Variable::new("host", "api.example.com"),
                Variable::new("token", "abc").tagged("Prod"),
            ],
        ),
    ]
}

#[test]
fn the_switch_only_filters_rows() {
    let local = Scope::resolve(shop_layers(), "Local");
    let prod = Scope::resolve(shop_layers(), "Prod");
    assert_eq!(local.value("apiVersion"), Some("v2"));
    assert_eq!(prod.value("apiVersion"), Some("v2"));
    assert_eq!(local.value("token"), None);
    assert_eq!(prod.value("token"), Some("abc"));
}

#[test]
fn the_closest_place_wins() {
    let prod = Scope::resolve(shop_layers(), "Prod");
    let found = prod.get("userId").unwrap();
    assert_eq!(found.value, "42");
    assert_eq!(found.place, Place::Folder("Users".into()));
}

#[test]
fn in_one_place_the_environment_row_beats_the_all_row() {
    let layers = vec![Layer::new(
        Place::Folder("Shop".into()),
        vec![Variable::new("host", "everywhere"), Variable::new("host", "local box").tagged("Local")],
    )];
    assert_eq!(Scope::resolve(layers, "Local").value("host"), Some("local box"));
}

#[test]
fn a_nearer_all_row_beats_a_farther_environment_row() {
    let local = Scope::resolve(shop_layers(), "Local");
    let found = local.get("host").unwrap();
    assert_eq!(found.value, "shop.local");
    let prod = Scope::resolve(shop_layers(), "Prod");
    let found = prod.get("host").unwrap();
    assert_eq!(found.value, "api.example.com");
    assert_eq!(found.place, Place::Workspace);
}

#[test]
fn the_request_beats_everything() {
    let mut layers = shop_layers();
    layers[0].variables.push(Variable::new("userId", "7"));
    let found = Scope::resolve(layers, "Prod").get("userId").cloned().unwrap();
    assert_eq!((found.value.as_str(), found.place), ("7", Place::Request));
}

#[test]
fn turned_off_and_unnamed_rows_are_skipped() {
    let layers = vec![
        Layer::new(
            Place::Request,
            vec![
                Variable {
                    active: false,
                    ..Variable::new("userId", "off")
                },
                Variable::new("  ", "nameless"),
            ],
        ),
        Layer::new(Place::Workspace, vec![Variable::new("userId", "on")]),
    ];
    let scope = Scope::resolve(layers, "");
    assert_eq!(scope.value("userId"), Some("on"));
    assert_eq!(scope.names(), vec!["userId".to_string()]);
}

#[test]
fn with_no_environment_only_all_rows_count() {
    let scope = Scope::resolve(shop_layers(), "");
    assert_eq!(scope.value("userId"), Some("42"));
    assert_eq!(scope.value("token"), None);
}

#[test]
fn the_found_value_says_where_it_came_from() {
    let found = Scope::resolve(shop_layers(), "Prod").get("token").cloned().unwrap();
    assert_eq!(found.environment, "Prod");
    assert_eq!(found.place.label(), "Workspace");
}

#[test]
fn interpolation_fills_known_names_and_keeps_unknown_ones() {
    let scope = Scope::resolve(shop_layers(), "Prod");
    assert_eq!(
        scope.interpolate("https://{{host}}/{{ apiVersion }}/users/{{userId}}?x={{missing}}"),
        "https://api.example.com/v2/users/42?x={{missing}}"
    );
}

#[test]
fn all_means_every_environment() {
    assert!(Variable::new("a", "b").tagged("All").for_every_environment());
    assert_eq!(Variable::new("a", "b").tagged("Prod").environment_label(), "Prod");
    assert_eq!(Variable::new("a", "b").environment_label(), "All");
}

#[test]
fn secrets_are_marked_and_files_stay_compact() {
    let found = Scope::resolve(
        vec![Layer::new(Place::Workspace, vec![Variable::new("token", "s3cret").hidden()])],
        "",
    );
    assert!(found.get("token").unwrap().secret);
    let plain = serde_json::to_value(Variable::new("a", "b")).unwrap();
    assert_eq!(plain, serde_json::json!({"key": "a", "value": "b", "active": true}));
}

#[test]
fn spans_stop_at_line_ends_and_handle_wide_characters() {
    let spans = fs::scope::spans("é {{a}} {{b\n}} {{ c }}");
    let names: Vec<&str> = spans.iter().map(|(_, _, name)| name.as_str()).collect();
    assert_eq!(names, vec!["a", "c"]);
}

#[test]
fn one_name_groups_its_environments_and_keeps_true_duplicates_apart() {
    use fs::variable::{Variable, grouped};
    let rows = vec![
        Variable::new("userId", "1").tagged("Local"),
        Variable::new("region", "eu"),
        Variable::new("userId", "500").tagged("Prod"),
        Variable::new("userId", "9").tagged("Local"),
    ];
    let groups = grouped(&rows);
    assert_eq!(groups.len(), 3);
    assert_eq!(groups[0], vec![rows[0].clone(), rows[2].clone()]);
    assert_eq!(groups[1], vec![rows[1].clone()]);
    assert_eq!(groups[2], vec![rows[3].clone()]);
}
