use std::time::Duration;

use gpui_kit::component::ActiveTheme;
use gpui_kit::*;

use crate::ui::tokens::alpha;

const GLOW: Duration = Duration::from_millis(1400);
const GLOW_STRENGTH: f32 = 0.22;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AgentSpot {
    Address,
    Config,
}

#[derive(Default)]
pub struct AgentMark {
    visible: bool,
    spot: Option<AgentSpot>,
    touches: usize,
}

impl AgentMark {
    pub fn is_visible(&self) -> bool {
        self.visible
    }

    pub fn show(&mut self) {
        self.visible = true;
    }

    pub fn clear(&mut self) {
        self.visible = false;
        self.spot = None;
    }

    pub fn touch(&mut self, spot: AgentSpot) {
        self.visible = true;
        self.spot = Some(spot);
        self.touches += 1;
    }

    pub fn glow(&self, spot: AgentSpot, cx: &App) -> Option<AnyElement> {
        (self.spot == Some(spot)).then(|| {
            let color = cx.theme().primary;
            div()
                .absolute()
                .inset_0()
                .rounded_md()
                .with_animation(
                    ("agent-glow", self.touches),
                    Animation::new(GLOW),
                    move |this, progress| this.bg(alpha(color, GLOW_STRENGTH * (1. - progress))),
                )
                .into_any_element()
        })
    }
}
