#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reach {
    pub above: f32,
    pub below: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shares {
    pub page: f32,
    pub inner: f32,
}

pub fn share(delta: f32, page: Reach, inner: Reach) -> Shares {
    if delta < 0. {
        let page = delta.max(-page.below);
        let inner = (delta - page).max(-inner.below);
        Shares { page, inner }
    } else {
        let inner = delta.min(inner.above);
        let page = (delta - inner).min(page.above);
        Shares { page, inner }
    }
}
