use std::time::Duration;

use gpui_kit::component::input::CursorBlink;

const USUAL_BLINK: Duration = Duration::from_millis(500);
const STILL_AFTER: Duration = Duration::from_secs(5);

pub fn system_blink() -> CursorBlink {
    match blink_every() {
        Some(every) => CursorBlink::blinking(every).with_idle_timeout(STILL_AFTER),
        None => CursorBlink::steady(),
    }
}

#[cfg(windows)]
fn blink_every() -> Option<Duration> {
    use windows_sys::Win32::UI::WindowsAndMessaging::GetCaretBlinkTime;
    match unsafe { GetCaretBlinkTime() } {
        0 => Some(USUAL_BLINK),
        u32::MAX => None,
        every => Some(Duration::from_millis(every as u64)),
    }
}

#[cfg(not(windows))]
fn blink_every() -> Option<Duration> {
    Some(USUAL_BLINK)
}
