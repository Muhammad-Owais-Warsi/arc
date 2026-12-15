pub mod arc {
    use gpui_kit::{Action, actions};
    use schemars::JsonSchema;
    use serde::Deserialize;

    actions!(
        arc,
        [
            CopyAsCode,
            CopyAsCurl,
            DockSidebarLeft,
            DockSidebarRight,
            DockEnvPanelLeft,
            DockEnvPanelRight,
            DockAgentPanelLeft,
            DockAgentPanelRight,
            OpenSettings,
            OpenWorkspace,
            OpenSettingsFile,
            QuitArc,
            ShowWelcome,
            CopySettings,
            ThemeChange,
            ToggleFilePanel,
            ToggleEnvPanel,
            ToggleResponse,
            ToggleAgentPanel,
            ToggleThreads,
        ]
    );

    #[derive(Clone, PartialEq, Deserialize, JsonSchema, Action)]
    #[action(namespace = arc)]
    pub struct SwitchWorkspace(pub String);
}

pub mod agent {
    use gpui_kit::actions;

    actions!(agent, [NewThread, ToggleThreadHistory, DeleteThread, AllowOnce, AllowAlways, Reject]);
}

pub mod env {
    use gpui_kit::actions;

    actions!(env, [SaveEnv]);
}

pub mod settings {
    use gpui_kit::actions;

    actions!(settings, [SaveSettingsFile]);
}
