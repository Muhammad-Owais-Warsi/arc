use gpui_kit::*;

const HIDDEN_ORIGIN: f32 = -4000.;

pub fn in_background() -> bool {
    cfg!(debug_assertions) && std::env::var_os("ARC_DRIVE_BACKGROUND").is_some()
}

pub fn quiet(options: WindowOptions) -> WindowOptions {
    if !in_background() {
        return options;
    }
    WindowOptions {
        focus: false,
        window_bounds: Some(WindowBounds::Windowed(Bounds {
            origin: point(px(HIDDEN_ORIGIN), px(0.)),
            size: size(px(1536.), px(868.)),
        })),
        ..options
    }
}
