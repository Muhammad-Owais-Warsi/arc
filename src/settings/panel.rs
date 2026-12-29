use super::model::{AUTO_UPDATE_DESCRIPTION, AUTO_UPDATE_TITLE, AppSettings, ResponseDock, SidebarDock};
use crate::{
    ApiClient,
    theme::{get_active_theme, get_theme_config, get_themes},
    ui::IconName,
    update::Version,
};
use gpui_kit::component::{
    Icon, IndexPath, Sizable, Size, Theme,
    combobox::{Combobox, ComboboxEvent, ComboboxState},
    group_box::GroupBoxVariant,
    searchable_list::{SearchableListItem, SearchableVec},
    setting::{NumberFieldOptions, SettingField, SettingGroup, SettingItem, SettingPage, Settings},
    v_flex,
};
use gpui_kit::*;
use gpui_kit::{
    App, AppContext, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled, Window, px,
};

const SIDEBAR_WIDTH: Pixels = px(280.);

#[derive(Clone)]
struct FontItem {
    family: String,
}

impl FontItem {
    fn display_name(&self) -> SharedString {
        self.family.clone().into()
    }
}

impl SearchableListItem for FontItem {
    type Value = String;

    fn title(&self) -> SharedString {
        self.display_name()
    }

    fn value(&self) -> &Self::Value {
        &self.family
    }
}

type FontSelect = ComboboxState<SearchableVec<FontItem>>;
type ThemeSelect = ComboboxState<SearchableVec<ThemeItem>>;

#[derive(Clone)]
struct ThemeItem {
    name: String,
}

impl SearchableListItem for ThemeItem {
    type Value = String;

    fn title(&self) -> SharedString {
        self.name.clone().into()
    }

    fn value(&self) -> &Self::Value {
        &self.name
    }
}

fn apply_theme(name: &str, cx: &mut App) {
    crate::theme::apply_theme(name, cx);
}

pub struct SettingsPanel {
    font_state: Option<Entity<FontSelect>>,
    buffer_font_state: Option<Entity<FontSelect>>,
    theme_state: Option<Entity<ThemeSelect>>,
    client: Option<WeakEntity<ApiClient>>,
}

impl SettingsPanel {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            font_state: None,
            buffer_font_state: None,
            theme_state: None,
            client: None,
        }
    }

    pub fn set_client(&mut self, client: WeakEntity<ApiClient>) {
        self.client = Some(client);
    }

    fn font_combobox(
        window: &mut Window,
        cx: &mut Context<Self>,
        apply: impl Fn(String, &mut App) + 'static,
    ) -> Entity<FontSelect> {
        let fonts: Vec<FontItem> = cx
            .text_system()
            .all_font_names()
            .into_iter()
            .map(|f| FontItem { family: f })
            .collect();
        let entity: Entity<FontSelect> = cx.new(|cx| {
            ComboboxState::new(
                SearchableVec::new(fonts),
                vec![IndexPath::default()],
                window,
                cx,
            )
            .searchable(true)
        });

        cx.subscribe_in(
            &entity,
            window,
            move |_this: &mut SettingsPanel,
                  _,
                  event: &ComboboxEvent<SearchableVec<FontItem>>,
                  _,
                  cx| {
                if let ComboboxEvent::Confirm(selected) = event {
                    if let Some(val) = selected.first() {
                        apply(val.clone(), cx);
                        AppSettings::save(cx);
                    }
                }
            },
        )
        .detach();

        entity
    }

    fn ensure_font_states(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.font_state.is_none() {
            self.font_state = Some(Self::font_combobox(window, cx, |family, cx| {
                crate::ui::zed_theme::update(cx, |theme| theme.font_family = family.clone().into());
                AppSettings::global_mut(cx).font.family = family;
            }));
        }
        if self.buffer_font_state.is_none() {
            self.buffer_font_state = Some(Self::font_combobox(window, cx, |family, cx| {
                crate::ui::zed_theme::update(cx, |theme| theme.mono_font_family = family.clone().into());
                AppSettings::global_mut(cx).font.buffer_family = family;
            }));
        }
    }

    fn ensure_theme_state(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.theme_state.is_some() {
            return;
        }

        let themes: Vec<ThemeItem> = get_themes(cx)
            .into_iter()
            .map(|(_, label)| ThemeItem {
                name: label.to_string(),
            })
            .collect();
        let entity: Entity<ThemeSelect> = cx.new(|cx| {
            ComboboxState::new(
                SearchableVec::new(themes),
                vec![IndexPath::default()],
                window,
                cx,
            )
            .searchable(true)
        });

        cx.subscribe_in(
            &entity,
            window,
            |_this: &mut SettingsPanel,
             _,
             event: &ComboboxEvent<SearchableVec<ThemeItem>>,
             _,
             cx| {
                if let ComboboxEvent::Confirm(selected) = event {
                    if let Some(val) = selected.first() {
                        apply_theme(val, cx);
                    }
                }
            },
        )
        .detach();

        self.theme_state = Some(entity);
    }

    fn appearance_settings(
        theme_state: Entity<ThemeSelect>,
        font_state: Entity<FontSelect>,
        buffer_font_state: Entity<FontSelect>,
        cx: &Context<Self>,
    ) -> Vec<SettingGroup> {
        let _ = cx;
        vec![
            SettingGroup::new().title("Appearance").items(vec![
                SettingItem::new(
                    "Theme",
                    SettingField::<SharedString>::render(move |_options, _window, _cx| {
                        Combobox::new(&theme_state)
                            .placeholder("Search and select a theme")
                            .search_placeholder("Search themes...")
                            .w(rems(13.))
                    }),
                )
                .description("Select the application theme.")
                .disabled(false),
            ]),
            SettingGroup::new().title("Font").items(vec![
                SettingItem::new(
                    "UI Font",
                    SettingField::<SharedString>::render(move |_options, _window, _cx| {
                        Combobox::new(&font_state)
                            .placeholder("Search and select a font")
                            .search_placeholder("Search fonts...")
                            .w(rems(13.))
                    }),
                )
                .description("Labels, buttons and menus.")
                .disabled(false),
                SettingItem::new(
                    "Editor Font",
                    SettingField::<SharedString>::render(move |_options, _window, _cx| {
                        Combobox::new(&buffer_font_state)
                            .placeholder("Search and select a font")
                            .search_placeholder("Search fonts...")
                            .w(rems(13.))
                    }),
                )
                .description("Bodies, responses and code.")
                .disabled(false),
                SettingItem::new(
                    "Font Size",
                    SettingField::number_input(
                        NumberFieldOptions {
                            min: 8.0,
                            max: 72.0,
                            ..Default::default()
                        },
                        |cx: &App| Theme::global(cx).font_size.as_f32() as f64,
                        |val: f64, cx: &mut App| {
                            crate::ui::zed_theme::update(cx, |theme| theme.font_size = px(val as f32));
                            AppSettings::global_mut(cx).font.size = val as f32;
                            AppSettings::save(cx);
                        },
                    )
                    .default_value(16.0),
                )
                .description("Between 8 and 72.")
                .disabled(false),
                SettingItem::new(
                    "Editor Font Size",
                    SettingField::number_input(
                        NumberFieldOptions {
                            min: 8.0,
                            max: 72.0,
                            ..Default::default()
                        },
                        |cx: &App| Theme::global(cx).mono_font_size.as_f32() as f64,
                        |val: f64, cx: &mut App| {
                            crate::ui::zed_theme::update(cx, |theme| theme.mono_font_size = px(val as f32));
                            AppSettings::global_mut(cx).font.buffer_size = val as f32;
                            AppSettings::save(cx);
                        },
                    )
                    .default_value(15.0),
                )
                .description("Between 8 and 72.")
                .disabled(false),
            ]),
            Self::update_settings(),
        ]
    }

    fn update_settings() -> SettingGroup {
        SettingGroup::new().title("Updates").item(
            SettingItem::new(
                AUTO_UPDATE_TITLE,
                SettingField::<bool>::switch(
                    |cx: &App| AppSettings::global(cx).auto_update,
                    |val: bool, cx: &mut App| {
                        AppSettings::global_mut(cx).auto_update = val;
                        AppSettings::save(cx);
                    },
                )
                .default_value(true),
            )
            .description(AUTO_UPDATE_DESCRIPTION),
        )
    }

    fn panels_settings(&self) -> SettingPage {
        let project_client = self.client.clone();
        let agent_client = self.client.clone();
        let response_client = self.client.clone();
        SettingPage::new("Panels")
            .resettable(false)
            .icon(Icon::new(IconName::PanelLeftOpen))
            .groups(vec![
                SettingGroup::new().title("File Panel").item(
                    SettingItem::new(
                        "Dock Position",
                        SettingField::<SharedString>::dropdown(
                            vec![
                                ("left".into(), "Dock Left".into()),
                                ("right".into(), "Dock Right".into()),
                            ],
                            |cx: &App| {
                                let dock = AppSettings::global(cx).panel.file_panel.sidebar_dock;
                                SharedString::from(if dock == SidebarDock::Right {
                                    "right"
                                } else {
                                    "left"
                                })
                            },
                            move |val: SharedString, cx: &mut App| {
                                let dock = if val == "right" {
                                    SidebarDock::Right
                                } else {
                                    SidebarDock::Left
                                };
                                match project_client.clone().and_then(|c| c.upgrade()) {
                                    Some(client) => client.update(cx, |c, cx| {
                                        c.set_file_dock(dock, cx);
                                    }),
                                    None => {
                                        AppSettings::global_mut(cx).panel.file_panel.sidebar_dock =
                                            dock;
                                        AppSettings::save(cx);
                                    }
                                }
                            },
                        )
                        .default_value("left"),
                    )
                    .description("Left or right side of the window."),
                ),
                SettingGroup::new().title("Agent Panel").item(
                    SettingItem::new(
                        "Dock Position",
                        SettingField::<SharedString>::dropdown(
                            vec![
                                ("left".into(), "Dock Left".into()),
                                ("right".into(), "Dock Right".into()),
                            ],
                            |cx: &App| {
                                let dock = AppSettings::global(cx).panel.agent_panel.sidebar_dock;
                                SharedString::from(if dock == SidebarDock::Right {
                                    "right"
                                } else {
                                    "left"
                                })
                            },
                            move |val: SharedString, cx: &mut App| {
                                let dock = if val == "right" {
                                    SidebarDock::Right
                                } else {
                                    SidebarDock::Left
                                };
                                match agent_client.clone().and_then(|c| c.upgrade()) {
                                    Some(client) => client.update(cx, |c, cx| {
                                        c.set_agent_dock(dock, cx);
                                    }),
                                    None => {
                                        AppSettings::global_mut(cx).panel.agent_panel.sidebar_dock =
                                            dock;
                                        AppSettings::save(cx);
                                    }
                                }
                            },
                        )
                        .default_value("right"),
                    )
                    .description("Left or right side of the window."),
                ),
                SettingGroup::new().title("Response Panel").item(
                    SettingItem::new(
                        "Dock Position",
                        SettingField::<SharedString>::dropdown(
                            vec![
                                ("bottom".into(), "Dock Bottom".into()),
                                ("right".into(), "Dock Right".into()),
                            ],
                            |cx: &App| {
                                let dock = AppSettings::global(cx)
                                    .playground
                                    .request_playground
                                    .response_dock;
                                SharedString::from(match dock {
                                    ResponseDock::Bottom => "bottom",
                                    ResponseDock::Right => "right",
                                })
                            },
                            move |val: SharedString, cx: &mut App| {
                                let dock = match val.as_ref() {
                                    "right" => ResponseDock::Right,
                                    _ => ResponseDock::Bottom,
                                };
                                match response_client.clone().and_then(|c| c.upgrade()) {
                                    Some(client) => client.update(cx, |c, cx| {
                                        c.set_response_dock(dock, cx);
                                    }),
                                    None => {
                                        AppSettings::global_mut(cx)
                                            .playground
                                            .request_playground
                                            .response_dock = dock;
                                        AppSettings::save(cx);
                                    }
                                }
                            },
                        )
                        .default_value("bottom"),
                    )
                    .description("Below the request, or beside it."),
                ),
            ])
    }

    fn agents_settings() -> SettingPage {
        SettingPage::new("Agents")
            .resettable(false)
            .icon(Icon::new(IconName::Sparkle))
            .group(
                SettingGroup::new().item(
                    SettingItem::new(
                        "Let Agents Read Variable Values",
                        SettingField::<bool>::switch(
                            |cx: &App| AppSettings::global(cx).agent.read_variable_values,
                            |val: bool, cx: &mut App| {
                                AppSettings::global_mut(cx).agent.read_variable_values = val;
                                AppSettings::save(cx);
                            },
                        )
                        .default_value(false),
                    )
                    .description(
                        "Agents see each variable's name and where it's set. Turn this on to let them read values too. Secret variables stay hidden, and agents can't turn this on.",
                    ),
                ),
            )
    }

    fn request_playground_settings() -> SettingPage {
        SettingPage::new("Request Playground")
            .resettable(false)
            .icon(Icon::new(IconName::Send))
            .group(
                SettingGroup::new().item(
                    SettingItem::new(
                        "Save on Close",
                        SettingField::<bool>::switch(
                            |cx: &App| {
                                AppSettings::global(cx)
                                    .playground
                                    .request_playground
                                    .save_on_close
                            },
                            |val: bool, cx: &mut App| {
                                AppSettings::global_mut(cx)
                                    .playground
                                    .request_playground
                                    .save_on_close = val;
                                AppSettings::save(cx);
                                cx.refresh_windows();
                            },
                        )
                        .default_value(false),
                    )
                    .description(
                        "Save the request when you close its tab.",
                    ),
                ),
            )
            .group(
                SettingGroup::new()
                    .title("History")
                    .item(
                        keep_setting(
                            "Responses to Keep",
                            &crate::response::history::KEEP_CHOICES,
                            crate::fs::history::DEFAULT_KEPT,
                            |settings| &mut settings.response_history,
                        )
                        .description("How many responses each saved request keeps, encrypted on this computer."),
                    )
                    .item(
                        keep_setting(
                            "Stress Tests to Keep",
                            &crate::stress::history::KEEP_CHOICES,
                            crate::stress::history::DEFAULT_KEPT,
                            |settings| &mut settings.stress_history,
                        )
                        .description("How many stress test runs each saved request keeps, encrypted on this computer."),
                    ),
            )
    }

    fn setting_pages(
        &self,
        theme_state: &Entity<ThemeSelect>,
        font_state: &Entity<FontSelect>,
        buffer_font_state: &Entity<FontSelect>,
        cx: &Context<Self>,
    ) -> Vec<SettingPage> {
        vec![
            SettingPage::new("General")
                .resettable(false)
                .default_open(true)
                .icon(Icon::new(IconName::SlidersHorizontal))
                .groups(Self::appearance_settings(
                    theme_state.clone(),
                    font_state.clone(),
                    buffer_font_state.clone(),
                    cx,
                )),
            self.panels_settings(),
            Self::request_playground_settings(),
            Self::agents_settings(),
            SettingPage::new("About")
                .icon(Icon::new(IconName::Info))
                .group(
                    SettingGroup::new().item(SettingItem::render(|_options, _, _cx| {
                        v_flex()
                            .gap_3()
                            .w_full()
                            .items_center()
                            .justify_center()
                            .child(Icon::new(IconName::Info))
                            .child(format!("Arc {}", Version::current()))
                            .child("Arc is a minimal and GPU-rendered API client built for speed")
                            .into_any_element()
                    })),
                ),
        ]
    }
}

impl Render for SettingsPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut header_style = gpui::StyleRefinement::default();
        header_style.flex_grow = Some(1.);
        header_style.flex_shrink = Some(1.);
        header_style.flex_basis = Some(gpui::relative(0.).into());

        self.ensure_font_states(window, cx);
        self.ensure_theme_state(window, cx);
        let font_state = self.font_state.as_ref().unwrap().clone();
        let buffer_font_state = self.buffer_font_state.as_ref().unwrap().clone();
        let theme_state = self.theme_state.as_ref().unwrap().clone();
        let active_font = Theme::global(cx).font_family.to_string();
        font_state.update(cx, |s, cx| {
            s.set_selected_values(&[active_font], window, cx);
        });
        let active_buffer_font = Theme::global(cx).mono_font_family.to_string();
        buffer_font_state.update(cx, |s, cx| {
            s.set_selected_values(&[active_buffer_font], window, cx);
        });
        let active_theme = get_active_theme(cx).to_string();
        theme_state.update(cx, |s, cx| {
            s.set_selected_values(&[active_theme], window, cx);
        });

        Settings::new("arc-settings")
            .sidebar_width(SIDEBAR_WIDTH)
            .with_size(Size::default())
            .with_group_variant(GroupBoxVariant::Outline)
            .header_style(&header_style)
            .pages(self.setting_pages(&theme_state, &font_state, &buffer_font_state, cx))
    }
}

fn keep_setting(
    title: &'static str,
    choices: &[usize],
    usual: usize,
    count_of: fn(&mut crate::settings::model::RequestPlaygroundSettings) -> &mut usize,
) -> SettingItem {
    let choices = choices
        .iter()
        .map(|count| {
            let label = match count {
                0 => "Off".to_string(),
                count => count.to_string(),
            };
            (SharedString::from(count.to_string()), SharedString::from(label))
        })
        .collect();
    SettingItem::new(
        title,
        SettingField::<SharedString>::dropdown(
            choices,
            move |cx: &App| {
                let mut settings = AppSettings::global(cx).playground.request_playground.clone();
                SharedString::from(count_of(&mut settings).to_string())
            },
            move |val: SharedString, cx: &mut App| {
                if let Ok(count) = val.parse() {
                    *count_of(&mut AppSettings::global_mut(cx).playground.request_playground) = count;
                    AppSettings::save(cx);
                }
            },
        )
        .default_value(usual.to_string()),
    )
}
