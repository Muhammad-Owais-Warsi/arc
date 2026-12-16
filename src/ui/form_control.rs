use gpui_kit::component::Sizable;
use gpui_kit::*;

const HEIGHT: Rems = rems(1.75);

pub trait FormControl: Sizable + Styled {
    fn form_control(self) -> Self {
        self.small().h(HEIGHT)
    }
}

impl<T: Sizable + Styled> FormControl for T {}
