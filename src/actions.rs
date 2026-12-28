pub mod arc {
    use gpui_kit::{Action, actions};
    use schemars::JsonSchema;
    use serde::Deserialize;

    actions!(
        arc,
        [
            CheckForUpdates,
            MakeVariable,
            CopyAsCode,
            CopyAsCurl,
            CopySystemSpecsIntoClipboard,
            CreateWorkspace,
            DecreaseBufferFontSize,
            DecreaseUiFontSize,
            DockSidebarLeft,
            DockSidebarRight,
            DockGitPanelLeft,
            DockGitPanelRight,
            DockAgentPanelLeft,
            DockAgentPanelRight,
            DockResponseBottom,
            DockResponseRight,
            FinishSetup,
            ImportBruno,
            ImportOpenApi,
            ImportPostman,
            IncreaseBufferFontSize,
            IncreaseUiFontSize,
            Minimize,
            OpenCookies,
            OpenDefaultKeymap,
            OpenDocs,
            OpenKeymap,
            OpenKeymapFile,
            OpenLicenses,
            OpenSettings,
            OpenWorkspace,
            OpenSettingsFile,
            OpenWorkspaceVariables,
            ReloadVariables,
            FindVariable,
            QuitArc,
            ResetBufferFontSize,
            ResetUiFontSize,
            RestartToUpdate,
            ShowWelcome,
            ShowWhatsNew,
            CopySettings,
            ThemeChange,
            ToggleFilePanel,
            ToggleGitPanel,
            ToggleResponse,
            ToggleAgentPanel,
            ToggleFullScreen,
            ToggleThreads,
            Zoom,
        ]
    );

    #[derive(Clone, PartialEq, Deserialize, JsonSchema, Action)]
    #[action(namespace = arc)]
    pub struct OpenFolderVariables(pub String);

    #[derive(Clone, PartialEq, Deserialize, JsonSchema, Action)]
    #[action(namespace = arc)]
    pub struct SwitchWorkspace(pub String);

    #[derive(Clone, PartialEq, Deserialize, JsonSchema, Action)]
    #[action(namespace = arc)]
    pub struct NewWorkspace(pub String);
}

pub mod agent {
    use gpui_kit::{Action, actions};
    use schemars::JsonSchema;
    use serde::Deserialize;

    actions!(
        agent,
        [
            NewThread,
            ToggleThreadHistory,
            DeleteThread,
            AllowOnce,
            AllowAlways,
            Reject,
            OpenAgentRegistry,
        ]
    );

    #[derive(Clone, PartialEq, Deserialize, JsonSchema, Action)]
    #[action(namespace = agent)]
    pub struct UseAgent(pub String);
}

pub mod settings {
    use gpui_kit::actions;

    actions!(settings, [SaveSettingsFile]);
}

pub mod command_palette {
    use gpui_kit::actions;

    actions!(command_palette, [Toggle]);
}

pub mod git {
    use gpui_kit::actions;

    actions!(
        git,
        [
            Branch,
            Commit,
            CopyBranchName,
            Fetch,
            ForcePush,
            Init,
            Pull,
            PullRebase,
            Push,
            RestoreTrackedFiles,
            StageAll,
            StashAll,
            StashPop,
            TrashUntrackedFiles,
            Uncommit,
            UnstageAll,
        ]
    );
}

pub mod theme {
    use gpui_kit::actions;

    actions!(theme, [ToggleMode]);
}

pub mod feedback {
    use gpui_kit::actions;

    actions!(feedback, [FileBugReport, RequestFeature]);
}

pub mod keymap_editor {
    use gpui_kit::actions;

    actions!(
        keymap_editor,
        [
            CopyAction,
            CopyContext,
            CreateBinding,
            DeleteBinding,
            EditBinding,
            ToggleConflictFilter,
            ToggleExactKeystrokeMatching,
            ToggleKeystrokeSearch,
        ]
    );
}
