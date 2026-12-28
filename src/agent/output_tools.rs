use std::path::{Path, PathBuf};

use gpui_kit::*;

use super::bridge::{Reply, confirm, masks_for, on_panel};
use super::panel_model::AgentPanel;
use super::redact::mask;
use super::tools::{CodeLanguage, GetCode, ReportFormat, SaveResponse, SaveStressReport};
use crate::code_gen::CodeScreen;
use crate::fs;
use crate::stress::Format;

const RELATIVE_FILE: &str = "Pass a full path, such as C:\\Users\\me\\Desktop\\report.html, or leave file out so the user can pick a place";

pub(super) async fn save_stress_report(
    panel: &WeakEntity<AgentPanel>,
    save: SaveStressReport,
    cx: &mut AsyncWindowContext,
) -> Reply {
    let format = match save.format {
        ReportFormat::Html => Format::Html,
        ReportFormat::Json => Format::Json,
        ReportFormat::Csv => Format::Csv,
        ReportFormat::Summary => Format::Summary,
    };
    let (text, name) = on_panel(panel, cx, |panel, _, cx| {
        let test = panel.find_stress_test(save.path.as_deref(), cx)?;
        let test = test.read(cx);
        if test.is_running() {
            return Err("The stress test is still running. Wait for it, or stop it with stop_stress_test".into());
        }
        let text = test
            .export_text(format, cx)
            .ok_or("This stress test has not run yet")?;
        Ok((text, test.export_name(format)))
    })?;
    if format == Format::Summary {
        return Ok(text);
    }
    write_file(panel, name, save.file, text.into_bytes(), "stress test report", cx).await
}

pub(super) fn stop_stress_test(panel: &AgentPanel, path: Option<&str>, cx: &mut App) -> Reply {
    let test = panel.find_stress_test(path, cx)?;
    if !test.read(cx).is_running() {
        return Err("That stress test is not running".into());
    }
    test.update(cx, |test, cx| test.halt(cx));
    Ok("Stopped the stress test. Its results so far are kept".into())
}

pub(super) async fn save_response(
    panel: &WeakEntity<AgentPanel>,
    save: SaveResponse,
    cx: &mut AsyncWindowContext,
) -> Reply {
    let (name, body) = on_panel(panel, cx, |panel, window, cx| {
        let playground = panel.bring_up(save.path.as_deref(), window, cx)?;
        let response = playground.read(cx).response_panel().clone();
        response
            .read(cx)
            .body_file()
            .ok_or_else(|| "This request has no response body to save".into())
    })?;
    write_file(panel, name, save.file, body, "response", cx).await
}

pub(super) fn cancel_request(
    panel: &mut AgentPanel,
    path: Option<&str>,
    window: &mut Window,
    cx: &mut Context<AgentPanel>,
) -> Reply {
    let playground = panel.bring_up(path, window, cx)?;
    if !playground.read(cx).is_sending() {
        return Err("That request is not being sent".into());
    }
    playground.update(cx, |playground, cx| {
        playground.cancel_pending();
        cx.notify();
    });
    Ok("Stopped".into())
}

pub(super) fn get_code(
    panel: &mut AgentPanel,
    get: GetCode,
    window: &mut Window,
    cx: &mut Context<AgentPanel>,
) -> Reply {
    let playground = panel.bring_up(get.path.as_deref(), window, cx)?;
    let request = playground.read(cx);
    let content = request.current_content(cx);
    let file = request.path();
    let content = fs::workspace::with_folders(content, file.as_deref().map(Path::new));
    let index = match get.language {
        CodeLanguage::Curl => 0,
        CodeLanguage::Fetch => 1,
        CodeLanguage::Axios => 2,
        CodeLanguage::Python => 3,
        CodeLanguage::Rust => 4,
    };
    let code = CodeScreen::generate_all(&fs::variables::request_for(&content, file.as_deref().map(Path::new)))
        .into_iter()
        .nth(index)
        .unwrap_or_default();
    Ok(mask(&code, &masks_for(&content, file.as_deref().map(Path::new))))
}

async fn write_file(
    panel: &WeakEntity<AgentPanel>,
    suggested: String,
    file: Option<String>,
    bytes: Vec<u8>,
    what: &str,
    cx: &mut AsyncWindowContext,
) -> Reply {
    let path = match file {
        Some(file) => {
            let path = PathBuf::from(file.trim());
            if !path.is_absolute() {
                return Err(RELATIVE_FILE.into());
            }
            let title = format!("Save the {what} here?");
            confirm(panel, title, path.display().to_string(), cx).await?;
            path
        }
        None => rfd::AsyncFileDialog::new()
            .set_file_name(&suggested)
            .save_file()
            .await
            .map(|picked| picked.path().to_path_buf())
            .ok_or("The user closed the save dialog without choosing a place")?,
    };
    let target = path.clone();
    cx.background_executor()
        .spawn(async move { fs::atomic::write(&target, bytes) })
        .await
        .map_err(|err| format!("Arc couldn't write {}: {err}", path.display()))?;
    Ok(format!("Saved the {what} to {}", path.display()))
}
