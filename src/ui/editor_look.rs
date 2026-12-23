use gpui_kit::component::Theme;
use gpui_kit::component::scroll::ScrollbarMode;
use gpui_kit::*;

use super::git_colors;

pub const EDITOR_TRACK: Pixels = px(15.);
const EDITOR_THUMB: Pixels = px(13.);
const EDITOR_THUMB_INSET: Pixels = px(1.);

pub struct EditorLook {
    child: AnyElement,
}

pub fn editor_look(child: impl IntoElement) -> EditorLook {
    EditorLook { child: child.into_any_element() }
}

struct Kept {
    success: Hsla,
    danger: Hsla,
    muted_foreground: Hsla,
    scrollbar: gpui_kit::base::ScrollbarTheme,
}

fn looked<R>(cx: &mut App, run: impl FnOnce(&mut App) -> R) -> R {
    let colors = git_colors(cx);
    let theme = cx.global_mut::<Theme>();
    let line_number = theme.highlight_theme.style.editor_line_number.unwrap_or(theme.muted_foreground);
    let mut kept = Kept {
        success: std::mem::replace(&mut theme.success, colors.added),
        danger: std::mem::replace(&mut theme.danger, colors.deleted),
        muted_foreground: std::mem::replace(&mut theme.muted_foreground, line_number),
        scrollbar: Default::default(),
    };
    let base = cx.global_mut::<gpui_kit::base::Theme>();
    let editor = editor_scrollbar(&base.scrollbar);
    kept.scrollbar = std::mem::replace(&mut base.scrollbar, editor);
    let result = run(cx);
    cx.global_mut::<gpui_kit::base::Theme>().scrollbar = kept.scrollbar;
    let theme = cx.global_mut::<Theme>();
    theme.success = kept.success;
    theme.danger = kept.danger;
    theme.muted_foreground = kept.muted_foreground;
    result
}

fn editor_scrollbar(panel: &gpui_kit::base::ScrollbarTheme) -> gpui_kit::base::ScrollbarTheme {
    let thumb = |thumb: gpui_kit::base::ScrollbarThumbStyle| thumb.width(EDITOR_THUMB).inset(EDITOR_THUMB_INSET).radius(Pixels::ZERO);
    let styles = panel
        .styles()
        .clone()
        .track(|track| track.width(EDITOR_TRACK))
        .track_hover(|track| track.width(EDITOR_TRACK))
        .track_active(|track| track.width(EDITOR_TRACK))
        .thumb(thumb)
        .thumb_hover(thumb)
        .thumb_active(thumb);
    panel.clone().with_mode(ScrollbarMode::Always).with_styles(styles)
}

impl Element for EditorLook {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let child = &mut self.child;
        (looked(cx, |cx| child.request_layout(window, cx)), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let child = &mut self.child;
        looked(cx, |cx| child.prepaint(window, cx));
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let child = &mut self.child;
        looked(cx, |cx| child.paint(window, cx));
    }
}
