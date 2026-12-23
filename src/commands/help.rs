use gpui_kit::*;

use crate::actions::arc::OpenLicenses;
use crate::actions::arc::OpenDocs;
use crate::actions::feedback::{FileBugReport, RequestFeature};

pub const REPOSITORY: &str = "https://github.com/Muhammad-Owais-Warsi/arc";
const DOCS: &str = "https://muhammad-owais-warsi.github.io/arc/docs/";
const LICENSES: &str = "https://muhammad-owais-warsi.github.io/arc/#licenses";
const REPORT_BUG: &str = "https://github.com/Muhammad-Owais-Warsi/arc/issues/new?labels=bug";
const REQUEST_FEATURE: &str =
    "https://github.com/Muhammad-Owais-Warsi/arc/issues/new?labels=enhancement";

pub fn bind<E: InteractiveElement>(root: E) -> E {
    root.on_action(|_: &OpenDocs, _, cx| cx.open_url(DOCS))
        .on_action(|_: &OpenLicenses, _, cx| cx.open_url(LICENSES))
        .on_action(|_: &FileBugReport, _, cx| cx.open_url(REPORT_BUG))
        .on_action(|_: &RequestFeature, _, cx| cx.open_url(REQUEST_FEATURE))
}
