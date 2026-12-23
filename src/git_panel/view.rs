use gpui_kit::component::button::Button;
use gpui_kit::component::command::{Command, CommandItem};
use gpui_kit::component::input::Textarea;
use gpui_kit::component::popover::Popover;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme, Disableable, Icon, Sizable, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::model::{GitPanel, PickerSpot, Place, Tab, branch_name, commit_label};
use super::row::{file_row, folder_row, line_counts, section_row};
use crate::actions::arc::CreateWorkspace;
use crate::git::changes::{LocalBranch, Section, Sync, ago, remote_url};
use crate::git::hosting::Hosting;
use crate::git::tree::{Row, folder_key, rows, section_key};
use crate::ui::metrics::{button as sizes, tab, text};
const BRANCH_PICKER_WIDTH: Rems = rems(30.);

use crate::ui::{GhostButton, IconName, Menu, MenuButton, MenuItem, PICKER_WIDTH, create_row, empty_state, picker_panel, split};

const NEW_GITHUB_REPOSITORY: &str = "https://github.com/new";

fn compact_height() -> Rems {
    rems(sizes::HEIGHT_COMPACT / text::UI_BASE)
}

fn bare_height() -> Rems {
    sizes::bare_size()
}

fn compact(button: Button) -> Button {
    button.xsmall().h(compact_height())
}

impl Render for GitPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match self.place() {
            Place::NoWorkspace => empty_state(
                "No Workspace",
                "Create Workspace",
                |window, cx| window.dispatch_action(Box::new(CreateWorkspace), cx),
                cx,
            )
            .into_any_element(),
            Place::Loading => div().flex_1().into_any_element(),
            Place::NotARepo => {
                let panel = cx.weak_entity();
                empty_state(
                    "No Git Repository",
                    "Initialize Repository",
                    move |_, cx| {
                        let _ = panel.update(cx, |panel, cx| panel.init_repository(cx));
                    },
                    cx,
                )
                .into_any_element()
            }
            Place::Repo => v_flex()
                .flex_1()
                .min_h_0()
                .child(self.render_tabs(cx))
                .child(match self.tab() {
                    Tab::Changes => self.render_changes(cx).into_any_element(),
                    Tab::History => self.render_history(cx).into_any_element(),
                })
                .into_any_element(),
        };
        v_flex()
            .id("git-panel")
            .key_context("GitPanel")
            .track_focus(self.focus())
            .size_full()
            .overflow_hidden()
            .text_sm()
            .bg(cx.theme().tokens.sidebar)
            .child(body)
    }
}

impl GitPanel {
    fn render_tabs(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let count = self.changes().entries.len();
        h_flex()
            .flex_none()
            .h(tab::height())
            .w_full()
            .child(self.tab_button("git-tab-changes", Tab::Changes, "Changes", Some(count), cx))
            .child(div().w(px(1.)).h_full().bg(cx.theme().border.opacity(0.6)))
            .child(self.tab_button("git-tab-history", Tab::History, "History", None, cx))
    }

    fn tab_button(
        &self,
        id: &'static str,
        tab_kind: Tab,
        label: &'static str,
        count: Option<usize>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let active = self.tab() == tab_kind;
        let hover = theme.secondary_hover;
        h_flex()
            .id(id)
            .flex_1()
            .h_full()
            .py_1()
            .gap_1()
            .justify_center()
            .cursor_pointer()
            .hover(move |tab| tab.bg(hover))
            .border_b_1()
            .map(|tab| match active {
                true => tab.border_color(transparent_black()).text_color(theme.foreground),
                false => tab
                    .bg(theme.background.opacity(0.6))
                    .border_color(theme.border.opacity(0.6))
                    .text_color(theme.muted_foreground),
            })
            .child(label)
            .children(count.filter(|count| *count > 0).map(|count| {
                div().text_xs().text_color(theme.muted_foreground).child(format!("({count})"))
            }))
            .on_click(cx.listener(move |this, _, _, cx| this.show(tab_kind, cx)))
    }

    fn render_changes(&self, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .flex_1()
            .min_h_0()
            .child(self.render_toolbar(cx))
            .when(!self.commit_editor_filled(), |changes| changes.child(self.render_list(cx)))
            .child(self.render_footer(cx))
    }

    fn render_toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let changes = self.changes();
        let label = if changes.all_staged() { "Unstage All" } else { "Stage All" };
        let panel = cx.weak_entity();
        let empty = changes.entries.is_empty();
        let muted = cx.theme().muted_foreground;
        h_flex()
            .flex_none()
            .min_h(tab::height())
            .w_full()
            .pl_1()
            .pr_2()
            .py(rems(0.25))
            .flex_wrap()
            .gap_1()
            .justify_between()
            .child(
                Button::new("git-view-diff")
                    .ghost_on_panel(cx)
                    .xsmall()
                    .h(compact_height())
                    .disabled(empty)
                    .child(
                        h_flex()
                            .gap_1()
                            .text_xs()
                            .text_color(muted)
                            .child(Icon::new(IconName::Diff).size(rems(0.875)))
                            .child("View Diff")
                            .child(line_counts(changes.total_lines(), cx)),
                    )
                    .tooltip("View Diff")
                    .on_click(cx.listener(|this, _, _, cx| this.open_whole_diff(cx))),
            )
            .child(split(
                compact(Button::new("git-stage-all"))
                    .inside_split(cx)
                    .label(label)
                    .disabled(empty)
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_all(cx))),
                MenuButton::new(
                    "git-stage-menu",
                    compact(Button::new("git-stage-more")).inside_split(cx).icon(IconName::ChevronDown),
                    Anchor::TopLeft,
                    move |menu, _, cx| stage_menu(menu, panel.clone(), cx),
                ),
                cx,
            ))
    }

    fn render_list(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let changes = self.changes();
        if changes.entries.is_empty() {
            return div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_color(cx.theme().muted_foreground)
                .child("No changes to commit")
                .into_any_element();
        }
        let panel = cx.weak_entity();
        let collapsed = self.collapsed();
        let shown: Vec<AnyElement> = rows(&changes.entries, collapsed)
            .into_iter()
            .enumerate()
            .map(|(ix, row)| match row {
                Row::Section(section) => {
                    let count = changes.in_section(section).count();
                    let folded = collapsed.contains(&section_key(section));
                    section_row(ix, section, count, self.group_tick(section, None), folded, panel.clone(), cx).into_any_element()
                }
                Row::Folder { section, path, label, depth } => {
                    let folded = collapsed.contains(&folder_key(section, &path));
                    let tick = self.group_tick(section, Some(&path));
                    folder_row(ix, section, path, label, depth, tick, folded, panel.clone(), cx).into_any_element()
                }
                Row::File { index, depth } => {
                    file_row(ix, index, &changes.entries[index], depth, panel.clone(), cx).into_any_element()
                }
            })
            .collect();
        div()
            .id("git-changes")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .children(shown)
            .into_any_element()
    }

    fn render_footer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (border, editor, muted) = (theme.border, theme.background, theme.muted_foreground);
        let mono = theme.mono_font_family.clone();
        let hidden = self.commit_editor_hidden();
        let filled = self.commit_editor_filled();
        let fill = if filled { (IconName::Minimize, "Collapse Commit Editor") } else { (IconName::Maximize, "Expand Commit Editor") };
        let toggle = if hidden { (IconName::ChevronUp, "Show Commit Editor") } else { (IconName::ChevronDown, "Hide Commit Editor") };
        v_flex()
            .map(|footer| if filled { footer.flex_1().min_h_0() } else { footer.flex_none() })
            .child(
                h_flex()
                    .w_full()
                    .px_2()
                    .py_1p5()
                    .gap_1()
                    .justify_between()
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .gap_px()
                            .child(Icon::new(IconName::GitBranch).size(rems(0.875)).text_color(muted.opacity(0.6)))
                            .child(div().min_w_0().child(self.render_branch_menu(cx))),
                    )
                    .children(self.render_sync(cx)),
            )
            .child(
                v_flex()
                    .w_full()
                    .when(filled, |commit| commit.flex_1().min_h_0())
                    .border_t_1()
                    .border_color(border)
                    .bg(editor)
                    .when(!hidden, |commit| {
                        commit.child(
                            h_flex()
                                .group("git-commit-editor")
                                .w_full()
                                .items_start()
                                .when(filled, |row| row.flex_1().min_h_0())
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .h_full()
                                        .pt_2()
                                        .px_2()
                                        .cursor_text()
                                        .font_family(mono)
                                        .text_xs()
                                        .child(Textarea::new(self.message()).appearance(false).xsmall()),
                                )
                                .child(
                                    div().p_1p5().invisible().group_hover("git-commit-editor", |icons| icons.visible()).child(
                                        Button::new("git-fill-commit-editor")
                                            .ghost_on_panel(cx)
                                            .xsmall()
                                            .icon(fill.0)
                                            .text_color(muted)
                                            .tooltip(fill.1)
                                            .on_click(cx.listener(|this, _, _, cx| this.toggle_commit_editor_fill(cx))),
                                    ),
                                ),
                        )
                    })
                    .child(
                        h_flex()
                            .w_full()
                            .p_1p5()
                            .justify_between()
                            .child(
                                Button::new("git-toggle-commit-editor")
                                    .ghost_on_panel(cx)
                                    .xsmall()
                                    .icon(toggle.0)
                                    .tooltip(toggle.1)
                                    .on_click(cx.listener(|this, _, _, cx| this.toggle_commit_editor(cx))),
                            )
                            .child(self.render_commit(cx)),
                    ),
            )
            .children(self.render_last_commit(cx))
    }

    fn render_branch_menu(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let label = self.changes().branch.name.clone().unwrap_or_else(|| "Detached".to_string());
        let panel = cx.weak_entity();
        let opening = panel.clone();
        Popover::new("git-branch-picker")
            .appearance(false)
            .anchor(Anchor::BottomLeft)
            .open(self.branch_picker_open_at(PickerSpot::Panel))
            .on_open_change(move |open, window, cx| {
                let _ = opening.update(cx, |panel, cx| panel.place_branch_picker(open.then_some(PickerSpot::Panel), window, cx));
            })
            .trigger(
                Button::new("git-branch")
                    .label(label)
                    .xsmall()
                    .h(bare_height())
                    .ghost_on_panel(cx)
                    .tooltip("Switch Branch"),
            )
            .content(move |_, _, cx| branch_picker(panel.clone(), cx))
    }

    fn render_sync(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let sync = self.changes().branch.sync()?;
        let (icon, label, tooltip) = match sync {
            Sync::Fetch => (IconName::RefreshCw, "Fetch".to_string(), "Check the remote for new commits"),
            Sync::Pull(n) => (IconName::ArrowDown, format!("Pull {n}"), "Bring in commits from the remote"),
            Sync::Push(n) => (IconName::ArrowUp, format!("Push {n}"), "Send your commits to the remote"),
            Sync::Publish => (IconName::ArrowUpFromLine, "Publish".to_string(), "Push this branch to the remote for the first time"),
        };
        let label = self.remote().map(|doing| format!("{doing}…")).unwrap_or(label);
        let panel = cx.weak_entity();
        let hosting = self.hosting().cloned();
        let branch = &self.changes().branch;
        let published = branch.upstream.as_ref().and(branch.name.clone());
        let button = compact(Button::new("git-sync"))
            .inside_split(cx)
            .icon(icon)
            .label(label)
            .disabled(self.remote().is_some());
        let main = if sync == Sync::Publish && !self.has_remote() {
            self.render_remote_picker(button, cx).into_any_element()
        } else {
            button
                .tooltip(tooltip)
                .on_click(cx.listener(|this, _, _, cx| this.sync(cx)))
                .into_any_element()
        };
        Some(split(
            main,
            MenuButton::new(
                "git-sync-menu",
                compact(Button::new("git-sync-more")).inside_split(cx).icon(IconName::ChevronDown),
                Anchor::BottomRight,
                move |menu, _, _| {
                    let links = hosting.clone().map(|hosting| Links { hosting, published: published.clone() });
                    sync_menu(menu, panel.clone(), links)
                },
            ),
            cx,
        ))
    }

    fn render_remote_picker(&self, trigger: Button, cx: &mut Context<Self>) -> impl IntoElement {
        let picker = self.remote_picker().clone();
        let panel = cx.weak_entity();
        let opening = panel.clone();
        Popover::new("git-remote-picker")
            .appearance(false)
            .anchor(Anchor::BottomRight)
            .open(self.remote_picker_open())
            .on_open_change(move |open, window, cx| {
                let _ = opening.update(cx, |panel, cx| panel.set_remote_picker_open(*open, window, cx));
            })
            .trigger(trigger)
            .content(move |_, _, cx| {
                let typed = picker.read(cx).query(cx);
                let publish = remote_url(&typed).map(|url| {
                    CommandItem::new()
                        .label(format!("Publish to {url}"))
                        .icon(IconName::CloudUpload)
                        .keywords([typed.to_string()])
                });
                let offset = usize::from(publish.is_some());
                let create = CommandItem::new()
                    .label("Create a repository on GitHub")
                    .icon(IconName::ExternalLink)
                    .keywords([typed.to_string()]);
                let panel = panel.clone();
                picker_panel(
                    Command::new(&picker)
                        .bordered(false)
                        .placeholder("Paste the repository URL…")
                        .w(PICKER_WIDTH)
                        .items(publish.into_iter().chain([create]))
                        .on_confirm(move |index, _, cx| {
                            if index.row < offset {
                                let _ = panel.update(cx, |panel, cx| panel.publish_to_typed(cx));
                            } else {
                                cx.open_url(NEW_GITHUB_REPOSITORY);
                            }
                        }),
                    cx,
                )
                .into_any_element()
            })
    }

    fn render_commit(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let label = commit_label(self.changes().commit_scope(), self.amend());
        let amend = self.amend();
        let can_amend = !self.history().is_empty();
        let panel = cx.weak_entity();
        split(
            compact(Button::new("git-commit"))
                .inside_split(cx)
                .label(label)
                .disabled(!self.can_commit(cx))
                .on_click(cx.listener(|this, _, window, cx| this.commit(window, cx))),
            MenuButton::new(
                "git-commit-menu",
                compact(Button::new("git-commit-more")).inside_split(cx).icon(IconName::ChevronDown),
                Anchor::BottomRight,
                move |menu, _, _| {
                    let panel = panel.clone();
                    menu.item(
                        MenuItem::new("Amend Last Commit", move |window, cx| {
                            let _ = panel.update(cx, |panel, cx| panel.toggle_amend(window, cx));
                        })
                        .checked(amend)
                        .disabled(!can_amend),
                    )
                },
            ),
            cx,
        )
    }

    fn render_last_commit(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let commit = self.history().first()?;
        let theme = cx.theme();
        let hover = theme.secondary_hover;
        let link = self.hosting().map(|hosting| (hosting.name(), hosting.commit(&commit.sha)));
        Some(
            h_flex()
                .p_1p5()
                .gap_1p5()
                .justify_between()
                .border_t_1()
                .border_color(theme.border.opacity(0.8))
                .child(
                    div()
                        .id("git-last-commit")
                        .min_w_0()
                        .px_1()
                        .rounded_sm()
                        .truncate()
                        .text_xs()
                        .child(commit.subject.clone())
                        .when_some(link, |subject, (name, link)| {
                            subject
                                .cursor_pointer()
                                .hover(move |subject| subject.bg(hover))
                                .tooltip(move |window, cx| Tooltip::new(format!("Open on {name}")).build(window, cx))
                                .on_click(move |_, _, cx| cx.open_url(&link))
                        }),
                )
                .child(
                    Button::new("git-uncommit")
                        .icon(IconName::Undo2)
                        .xsmall()
                        .ghost_on_panel(cx)
                        .tooltip("Uncommit")
                        .on_click(cx.listener(|this, _, window, cx| this.uncommit(window, cx))),
                ),
        )
    }

    fn render_history(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        if self.history().is_empty() {
            return div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_color(theme.muted_foreground)
                .child("No Commits Yet")
                .into_any_element();
        }
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_secs() as i64)
            .unwrap_or(0);
        let hosting = self.hosting().cloned();
        let commits = self.history().iter().map(|commit| {
            let link = hosting.as_ref().map(|hosting| (hosting.name(), hosting.commit(&commit.sha)));
            v_flex()
                .id(SharedString::from(commit.sha.clone()))
                .when_some(link, |row, (name, link)| {
                    row.cursor_pointer()
                        .hover(|style| style.bg(theme.list_hover))
                        .tooltip(move |window, cx| Tooltip::new(format!("Open on {name}")).build(window, cx))
                        .on_click(move |_, _, cx| cx.open_url(&link))
                })
                .px_2()
                .py_1p5()
                .gap_0p5()
                .border_b_1()
                .border_color(theme.border)
                .child(div().truncate().text_color(theme.foreground).child(commit.subject.clone()))
                .child(
                    div()
                        .text_xs()
                        .truncate()
                        .text_color(theme.muted_foreground)
                        .child(format!("{} · {} · {}", commit.author, ago(now - commit.time), short(&commit.sha))),
                )
        });
        div()
            .id("git-history")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .children(commits)
            .into_any_element()
    }
}

fn short(sha: &str) -> &str {
    sha.get(..7).unwrap_or(sha)
}

fn stage_menu(menu: Menu, panel: WeakEntity<GitPanel>, cx: &App) -> Menu {
    let Some(state) = panel.upgrade() else {
        return menu;
    };
    let state = state.read(cx);
    let changes = state.changes();
    let any = !changes.entries.is_empty();
    let staged = changes.entries.iter().any(|entry| entry.staged.is_some());
    let tracked = changes.in_section(Section::Tracked).next().is_some();
    let new_files = changes.in_section(Section::Untracked).next().is_some();
    let has_stash = state.has_stash();
    let all_staged = changes.all_staged();
    let item = |label: &'static str, enabled: bool, run: fn(&mut GitPanel, &mut Window, &mut Context<GitPanel>)| {
        let panel = panel.clone();
        MenuItem::new(label, move |window, cx| {
            let _ = panel.update(cx, |panel, cx| run(panel, window, cx));
        })
        .disabled(!enabled)
    };
    menu.item(item("Stage All", any && !all_staged, |panel, _, cx| panel.stage_all(cx)))
        .item(item("Unstage All", staged, |panel, _, cx| panel.unstage_all(cx)))
        .separator()
        .item(item("Stash All", any, |panel, _, cx| panel.stash(true, cx)))
        .item(item("Stash Tracked", tracked, |panel, _, cx| panel.stash(false, cx)))
        .item(item("Stash Pop", has_stash, |panel, _, cx| panel.stash_pop(cx)))
        .separator()
        .item(item("Discard Tracked Changes", tracked, |_, window, cx| {
            defer(window, cx.weak_entity(), GitPanel::ask_discard_tracked)
        }))
        .item(item("Trash Untracked Files", new_files, |_, window, cx| {
            defer(window, cx.weak_entity(), GitPanel::ask_trash_new)
        }))
}

fn sync_menu(menu: Menu, panel: WeakEntity<GitPanel>, links: Option<Links>) -> Menu {
    let item = |label: &'static str, run: fn(&mut GitPanel, &mut Window, &mut Context<GitPanel>)| {
        let panel = panel.clone();
        MenuItem::new(label, move |window, cx| {
            let _ = panel.update(cx, |panel, cx| run(panel, window, cx));
        })
    };
    let menu = menu
        .item(item("Fetch", |panel, _, cx| panel.fetch(cx)))
        .item(item("Pull", |panel, _, cx| panel.pull(cx)))
        .item(item("Pull (Rebase)", |panel, _, cx| panel.pull_rebase(cx)))
        .separator()
        .item(item("Push", |panel, _, cx| panel.push(cx)))
        .item(item("Force Push", |_, window, cx| defer(window, cx.weak_entity(), GitPanel::ask_force_push)));
    let Some(links) = links else {
        return menu;
    };
    let page = match &links.published {
        Some(branch) => links.hosting.branch(branch),
        None => links.hosting.page.clone(),
    };
    let menu = menu
        .separator()
        .item(MenuItem::link(format!("Open on {}", links.hosting.name()), page));
    match &links.published {
        Some(branch) => menu.item(MenuItem::link(
            links.hosting.pull_request_label(),
            links.hosting.new_pull_request(branch),
        )),
        None => menu,
    }
}

struct Links {
    hosting: Hosting,
    published: Option<String>,
}

pub fn branch_picker(panel: WeakEntity<GitPanel>, cx: &App) -> AnyElement {
    let Some(entity) = panel.upgrade() else {
        return div().into_any_element();
    };
    let state = entity.read(cx);
    let base = state.changes().branch.name.clone().unwrap_or_else(|| "this commit".to_string());
    let branches = state.branches().to_vec();
    let picker = state.branch_picker().clone();
    let existing: Vec<SharedString> = branches.iter().map(|branch| branch.name.clone().into()).collect();
    let typed = picker.read(cx).query(cx);
    let query = branch_name(&typed);
    let create = match state.has_commits() {
        true => create_row(&typed, &query, &existing, |name| format!("Create Branch: \"{name}\" from {base}")),
        false => (!query.is_empty()).then(|| {
            CommandItem::new()
                .label("Make the first commit to create more branches")
                .icon(IconName::Info)
                .keywords([typed.to_string()])
        }),
    };
    let items: Vec<CommandItem> = branches.iter().map(|branch| branch_item(branch, &panel)).chain(create).collect();
    let count = branches.len();
    picker_panel(
        Command::new(&picker)
            .bordered(false)
            .placeholder("Switch or type to create a branch…")
            .w(BRANCH_PICKER_WIDTH)
            .items(items)
            .on_confirm(move |index, _, cx| {
                let _ = panel.update(cx, |panel, cx| panel.pick_branch(index.row.min(count), cx));
            }),
        cx,
    )
    .into_any_element()
}

fn branch_item(branch: &LocalBranch, panel: &WeakEntity<GitPanel>) -> CommandItem {
    let branch = branch.clone();
    let panel = panel.clone();
    CommandItem::new().label(branch.name.clone()).child(move |_, cx| branch_row(&branch, &panel, cx))
}

fn branch_row(branch: &LocalBranch, panel: &WeakEntity<GitPanel>, cx: &App) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    let name = branch.name.as_str();
    let group = SharedString::from(format!("branch-{name}"));
    let action = |id: &str, icon: IconName, tooltip: &'static str| {
        Button::new(SharedString::from(format!("{id}-{name}")))
            .xsmall()
            .ghost_on_panel(cx)
            .icon(icon)
            .tooltip(tooltip)
    };
    let deleted = (panel.clone(), name.to_string());
    let delete = action("delete-branch", IconName::Trash, "Delete Branch").on_click(move |_, window, cx| {
        cx.stop_propagation();
        let (panel, name) = deleted.clone();
        let _ = panel.update(cx, |panel, cx| panel.ask_delete_branch(name, window, cx));
    });
    let details: Vec<&str> = [branch.author.as_str(), branch.when.as_str(), branch.subject.as_str()]
        .into_iter()
        .filter(|detail| !detail.is_empty())
        .collect();
    let marker = match branch.current {
        true => Icon::new(IconName::Check).size_4().text_color(cx.theme().primary),
        false => Icon::new(IconName::GitBranch).size_4().text_color(muted),
    };
    h_flex()
        .group(group.clone())
        .flex_1()
        .min_w_0()
        .py_0p5()
        .gap_3()
        .child(marker)
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(div().truncate().child(name.to_string()))
                .when(!details.is_empty(), |rows| {
                    rows.child(div().truncate().text_xs().text_color(muted).child(details.join("  •  ")))
                }),
        )
        .child(
            h_flex()
                .opacity(0.)
                .group_hover(group, |style| style.opacity(1.))
                .when(!branch.current, |actions| actions.child(delete)),
        )
        .into_any_element()
}

fn defer(window: &mut Window, panel: WeakEntity<GitPanel>, run: fn(&mut GitPanel, &mut Window, &mut Context<GitPanel>)) {
    window.on_next_frame(move |window, cx| {
        let _ = panel.update(cx, |panel, cx| run(panel, window, cx));
    });
}
