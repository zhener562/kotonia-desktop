//! "Use from phone": let a paired phone run tasks on this PC (2026-12-04).
//!
//! While on, the app runs kotonia-cli's daemon in the background: one
//! outbound WebSocket to kotonia.ai that the backend relays tasks,
//! approvals and the event stream through. No port is opened and the phone
//! does not have to be on the same network.
//!
//! Who may drive this PC is decided server-side
//! (`hage/backend/src/handlers/agent_pairing.rs`): only phones that scanned
//! this PC's QR code. A device switches into that mode the moment it makes
//! its first pairing offer, so `remote_start` makes one *before* it
//! connects — otherwise, for the window between connecting and the first
//! QR, any logged-in session of the owner could run commands here.
//!
//! Tasks from the phone run with the same allowlist approval as the
//! window, in the same default workspace; requests to approve go to the
//! phone (the person who asked), not to this window.

use std::sync::Arc;

use qrcode::{render::svg, QrCode};
use serde::Serialize;
use tauri::State;

use kotonia_cli::agent::approval::ApprovalMode;
use kotonia_cli::daemon::DaemonConfig;

use crate::commands::{default_workspace_root, DEFAULT_MODEL};
use crate::state::AppState;

#[derive(Serialize)]
pub struct RemoteStatus {
    pub running: bool,
    pub logged_in: bool,
}

#[derive(Serialize)]
pub struct QrPayload {
    pub url: String,
    /// Inline SVG, ready for `innerHTML`. Generated locally from `url`.
    pub svg: String,
    pub expires_in: i64,
}

fn qr_svg(url: &str) -> Result<String, String> {
    let code = QrCode::new(url.as_bytes()).map_err(|e| format!("qr: {e}"))?;
    Ok(code
        .render::<svg::Color>()
        .min_dimensions(220, 220)
        .quiet_zone(true)
        .build())
}

fn paired() -> Result<kotonia_cli::config::DaemonStoredConfig, String> {
    kotonia_cli::config::load().ok_or_else(|| "not logged in".to_string())
}

#[tauri::command]
pub fn remote_status(state: State<'_, AppState>) -> RemoteStatus {
    let running = state
        .remote_daemon
        .lock()
        .unwrap()
        .as_ref()
        .is_some_and(|h| !h.is_finished());
    RemoteStatus {
        running,
        logged_in: kotonia_cli::config::load().is_some(),
    }
}

#[tauri::command]
pub async fn remote_start(state: State<'_, AppState>) -> Result<(), String> {
    if remote_status(state.clone()).running {
        return Ok(());
    }
    let cfg = paired()?;
    // Lock the device to paired phones before the socket opens (see the
    // module docs). The offer itself is thrown away; it expires unused.
    kotonia_cli::pairing::create_offer(&cfg.server, &cfg.device_id, &cfg.device_token).await?;

    let config = DaemonConfig {
        server: cfg.server,
        device_id: cfg.device_id,
        device_token: cfg.device_token,
        model: DEFAULT_MODEL.to_string(),
        provider: None,
        engine: "react".to_string(),
        // Inside the trusted folders (the workspace + folders added here on the
        // PC) work runs without asking; anything else asks the phone.
        approval: ApprovalMode::Folder,
        in_place: true,
        // The phone's pairing is the gate; there is no Telegram/Discord
        // approval step in the desktop.
        notifier: None::<Arc<dyn kotonia_cli::notifier::Notifier>>,
        workspace: Some(default_workspace_root()?),
    };
    let handle = tokio::spawn(async move {
        if let Err(e) = kotonia_cli::daemon::run(config).await {
            eprintln!("[remote] daemon stopped: {e}");
        }
    });
    *state.remote_daemon.lock().unwrap() = Some(handle.abort_handle());
    Ok(())
}

#[tauri::command]
pub fn remote_stop(state: State<'_, AppState>) {
    if let Some(handle) = state.remote_daemon.lock().unwrap().take() {
        handle.abort();
    }
}

/// The folders the agent may change without asking, besides its workspace
/// (`~/.kotonia/trusted_folders.json`). Edited only here, on the PC: the
/// agent itself is refused any command naming that file.
#[tauri::command]
pub fn trusted_folders() -> Vec<String> {
    kotonia_cli::agent::folders::load()
        .into_iter()
        .map(|p| p.display().to_string())
        .collect()
}

#[tauri::command]
pub fn trusted_folders_add(path: String) -> Result<Vec<String>, String> {
    let mut list = kotonia_cli::agent::folders::load();
    list.push(std::path::PathBuf::from(path));
    kotonia_cli::agent::folders::save(&list)?;
    Ok(trusted_folders())
}

#[tauri::command]
pub fn trusted_folders_remove(path: String) -> Result<Vec<String>, String> {
    let list: Vec<_> = kotonia_cli::agent::folders::load()
        .into_iter()
        .filter(|p| p.display().to_string() != path)
        .collect();
    kotonia_cli::agent::folders::save(&list)?;
    Ok(trusted_folders())
}

/// A fresh single-use QR for a phone to scan (10 minutes).
#[tauri::command]
pub async fn remote_pair() -> Result<QrPayload, String> {
    let cfg = paired()?;
    let offer =
        kotonia_cli::pairing::create_offer(&cfg.server, &cfg.device_id, &cfg.device_token).await?;
    Ok(QrPayload {
        svg: qr_svg(&offer.url)?,
        url: offer.url,
        expires_in: offer.expires_in,
    })
}

/// The login code as a QR, so a phone that is already logged in can approve
/// this PC by scanning instead of typing the code into a browser.
#[tauri::command]
pub fn login_qr(verification_uri: String, user_code: String) -> Result<String, String> {
    let url = format!(
        "{}?code={}",
        verification_uri.trim_end_matches('/'),
        user_code
    );
    qr_svg(&url)
}
