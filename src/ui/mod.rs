pub mod zed_theme;
pub mod button;
pub mod tokens;
pub mod metrics;
pub mod ghost;
pub mod icons;
pub mod confirm;
pub mod dirty_dot;
pub mod method_tag;
pub mod theme_preview;
pub mod var_token;
pub mod var_input;

pub use ghost::GhostButton;
pub use icons::IconName;
pub fn icon_button_size() -> gpui_kit::component::Size {
    gpui_kit::component::Size::Size(gpui_kit::px(22.))
}

pub use confirm::confirm;
pub use dirty_dot::dirty_dot;
pub use method_tag::method_tag;
pub use theme_preview::theme_preview_demo;
