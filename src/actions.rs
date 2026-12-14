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
            OpenSettings,
            OpenSettingsFile,
            QuitArc,
            CopySettings,
            ThemeChange,
            ToggleFilePanel,
            ToggleEnvPanel,
            ToggleResponse,
            ToggleCommandPalette,
        ]
    );
}

pub mod env {
    use gpui_kit::actions;

    actions!(env, [SaveEnv]);
}

pub mod settings {
    use gpui_kit::actions;

    actions!(settings, [SaveSettingsFile]);
}
