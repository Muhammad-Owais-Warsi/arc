pub(crate) mod diff_page;
mod model;
mod row;
mod view;

pub use diff_page::{DiffPage, DiffTarget, OpenFile};
pub use model::{GitPanel, GitPanelEvent, PickerSpot, Place};
pub use view::branch_picker;
