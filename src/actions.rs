pub mod arc {
    use gpui_kit::actions;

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
            OpenSettingsFile,
            QuitArc,
            CopySettings,
            ThemeChange,
            ToggleFilePanel,
            ToggleEnvPanel,
            ToggleResponse,
            ToggleAgentPanel,
            ToggleThreads,
        ]
    );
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
