pub mod arc {
    use gpui_kit::{Action, actions};
    use schemars::JsonSchema;
    use serde::Deserialize;

    actions!(
        arc,
        [
            CheckForUpdates,
            CopyAsCode,
            CopyAsCurl,
            CreateWorkspace,
            DockSidebarLeft,
            DockSidebarRight,
            DockEnvPanelLeft,
            DockEnvPanelRight,
            DockGitPanelLeft,
            DockGitPanelRight,
            DockAgentPanelLeft,
            DockAgentPanelRight,
            DockResponseBottom,
            DockResponseRight,
            FinishSetup,
            ImportOpenApi,
            ImportPostman,
            OpenCookies,
            OpenSettings,
            OpenWorkspace,
            OpenSettingsFile,
            QuitArc,
            RestartToUpdate,
            ShowWelcome,
            ShowWhatsNew,
            CopySettings,
            ThemeChange,
            ToggleFilePanel,
            ToggleEnvPanel,
            ToggleGitPanel,
            ToggleResponse,
            ToggleAgentPanel,
            ToggleThreads,
        ]
    );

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

pub mod env {
    use gpui_kit::actions;

    actions!(env, [SaveEnv]);
}

pub mod settings {
    use gpui_kit::actions;

    actions!(settings, [SaveSettingsFile]);
}
