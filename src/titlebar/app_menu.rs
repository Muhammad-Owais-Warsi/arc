use gpui_kit::base::actions::{SelectLeft, SelectRight};
use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme, Selectable, Sizable, h_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::actions::arc::{
    CheckForUpdates, CopySettings, OpenSettings, OpenSettingsFile, QuitArc, ShowWelcome,
    ShowWhatsNew, ThemeChange,
};
use crate::agent::icon_button;
use crate::ui::metrics::button;
use crate::ui::tokens::alpha;
use crate::ui::{GhostButton, IconName, Menu, MenuItem};

use crate::commands::help::REPOSITORY;
const WINDOW_MARGIN: Pixels = px(8.);
const OPEN_TINT: f32 = 0.1;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Heading {
    Arc,
    Help,
}

impl Heading {
    const ALL: [Self; 2] = [Self::Arc, Self::Help];

    fn label(self) -> &'static str {
        match self {
            Self::Arc => "Arc",
            Self::Help => "Help",
        }
    }

    fn beside(self) -> Self {
        match self {
            Self::Arc => Self::Help,
            Self::Help => Self::Arc,
        }
    }

    fn fill(self, menu: Menu) -> Menu {
        match self {
            Self::Arc => menu
                .item(MenuItem::link("About Arc", REPOSITORY))
                .item(MenuItem::action("Check for Updates", Box::new(CheckForUpdates)))
                .separator()
                .item(MenuItem::action("Open Settings", Box::new(OpenSettings)))
                .item(MenuItem::action("Open Settings File", Box::new(OpenSettingsFile)))
                .item(MenuItem::action("Copy Settings", Box::new(CopySettings)))
                .separator()
                .item(MenuItem::action("Open Keymap", Box::new(crate::actions::arc::OpenKeymap)))
                .item(MenuItem::action("Open Keymap File", Box::new(crate::actions::arc::OpenKeymapFile)))
                .item(MenuItem::action("Open Default Key Bindings", Box::new(crate::actions::arc::OpenDefaultKeymap)))
                .separator()
                .item(MenuItem::submenu("Import From", |menu, _, _| {
                    menu.item(MenuItem::action("Postman", Box::new(crate::actions::arc::ImportPostman)))
                        .item(MenuItem::action("Bruno", Box::new(crate::actions::arc::ImportBruno)))
                        .item(MenuItem::action("OpenAPI", Box::new(crate::actions::arc::ImportOpenApi)))
                }))
                .item(MenuItem::action("Manage Cookies…", Box::new(crate::actions::arc::OpenCookies)))
                .separator()
                .item(MenuItem::action("Command Palette", Box::new(crate::actions::command_palette::Toggle)))
                .item(MenuItem::action("Select Theme...", Box::new(ThemeChange)))
                .separator()
                .item(MenuItem::action("Quit Arc", Box::new(QuitArc))),
            Self::Help => menu
                .item(MenuItem::action("What's New", Box::new(ShowWhatsNew)))
                .item(MenuItem::action("Documentation", Box::new(crate::actions::arc::OpenDocs)))
                .item(MenuItem::action("View Dependency Licenses", Box::new(crate::actions::arc::OpenLicenses)))
                .item(MenuItem::action("Show Welcome", Box::new(ShowWelcome)))
                .item(MenuItem::action("Copy System Specs", Box::new(crate::actions::arc::CopySystemSpecsIntoClipboard)))
                .separator()
                .item(MenuItem::action("File Bug Report...", Box::new(crate::actions::feedback::FileBugReport)))
                .item(MenuItem::action("Request Feature...", Box::new(crate::actions::feedback::RequestFeature)))
                .separator()
                .item(MenuItem::link("Arc Repository", REPOSITORY)),
        }
    }
}

struct Opened {
    heading: Heading,
    menu: Entity<Menu>,
    _dismissed: Subscription,
}

#[derive(Default)]
pub struct AppMenu {
    opened: Option<Opened>,
}

impl AppMenu {
    pub fn is_open(&self) -> bool {
        self.opened.is_some()
    }

    fn open(&mut self, heading: Heading, window: &mut Window, cx: &mut Context<Self>) {
        let returns_to = match &self.opened {
            Some(opened) if opened.heading == heading => return,
            Some(opened) => opened.menu.read(cx).returns_to(),
            None => window.focused(cx),
        };
        let menu = cx.new(|cx| heading.fill(Menu::new(returns_to, cx)));
        menu.focus_handle(cx).focus(window, cx);
        let dismissed = cx.subscribe(&menu, |this, menu, _: &DismissEvent, cx| {
            this.opened.take_if(|opened| opened.menu == menu);
            cx.notify();
        });
        self.opened = Some(Opened {
            heading,
            menu,
            _dismissed: dismissed,
        });
        cx.notify();
    }

    fn open_beside(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(opened) = &self.opened {
            self.open(opened.heading.beside(), window, cx);
        }
    }

    fn render_heading(&self, heading: Heading, cx: &mut Context<Self>) -> Div {
        let menu = self
            .opened
            .as_ref()
            .filter(|opened| opened.heading == heading)
            .map(|opened| opened.menu.clone());
        let primary = cx.theme().primary;
        let name = Button::new(heading.label())
            .ghost_on_bar(cx)
            .xsmall()
            .h(button::size())
            .px(button::spacing())
            .label(heading.label())
            .selected(menu.is_some())
            .when(menu.is_some(), |name| {
                name.bg(alpha(primary, OPEN_TINT)).text_color(primary)
            })
            .on_hover(cx.listener(move |this, is_hovered, window, cx| {
                if *is_hovered {
                    this.open(heading, window, cx);
                }
            }));
        div().relative().child(name).when_some(menu, |this, menu| {
            let list = anchored()
                .snap_to_window_with_margin(WINDOW_MARGIN)
                .child(div().pt_1().child(menu));
            this.child(div().absolute().top_full().left_0().child(deferred(list)))
        })
    }
}

impl Render for AppMenu {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let bar = h_flex()
            .occlude()
            .gap_0p5()
            .on_action(cx.listener(|this, _: &SelectLeft, window, cx| this.open_beside(window, cx)))
            .on_action(
                cx.listener(|this, _: &SelectRight, window, cx| this.open_beside(window, cx)),
            );
        if self.is_open() {
            return bar.children(Heading::ALL.map(|heading| self.render_heading(heading, cx)));
        }
        bar.child(
            icon_button("menu", IconName::Menu, "Open Application Menu", cx)
                .ghost_on_bar(cx)
                .on_click(cx.listener(|this, _, window, cx| this.open(Heading::Arc, window, cx))),
        )
    }
}
