use std::sync::atomic::{AtomicU64, Ordering};

use serde::Serialize;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

const DEFAULT_OVERLAY_OPACITY: f64 = 0.86;
static OVERLAY_OPACITY_BITS: AtomicU64 = AtomicU64::new(DEFAULT_OVERLAY_OPACITY.to_bits());

#[derive(Debug, Clone, Serialize)]
pub struct OverlayVisibilityStatus {
    pub exists: bool,
    pub visible: bool,
    pub always_on_top: bool,
    pub opacity: f64,
}

#[tauri::command]
pub fn open_overlay_window(app: AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("overlay") {
        configure_overlay_window(&window)?;
        window.show().map_err(|error| error.to_string())?;
        window.set_focus().map_err(|error| error.to_string())?;
        return Ok(());
    }

    let window = WebviewWindowBuilder::new(
        &app,
        "overlay",
        WebviewUrl::App("index.html?window=overlay".into()),
    )
    .title("AceCue Overlay")
    .inner_size(380.0, 600.0)
    .resizable(true)
    .decorations(false)
    .always_on_top(true)
    .visible_on_all_workspaces(true)
    .skip_taskbar(true)
    .shadow(true)
    .transparent(true)
    .build()
    .map_err(|error| error.to_string())?;

    configure_overlay_window(&window)?;

    Ok(())
}

#[tauri::command]
pub fn hide_overlay_window(app: AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("overlay") {
        window.hide().map_err(|error| error.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub fn get_overlay_visibility(app: AppHandle) -> Result<OverlayVisibilityStatus, String> {
    overlay_visibility_status(&app)
}

#[tauri::command]
pub async fn emergency_hide_overlay(app: AppHandle, pause_trigger: bool) -> Result<(), String> {
    hide_overlay_window(app.clone())?;
    if pause_trigger {
        crate::session::pause_trigger_from_shortcut(app).await?;
    }
    Ok(())
}

pub fn toggle_overlay_window(app: AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("overlay") {
        if window.is_visible().map_err(|error| error.to_string())? {
            window.hide().map_err(|error| error.to_string())?;
        } else {
            configure_overlay_window(&window)?;
            window.show().map_err(|error| error.to_string())?;
            window.set_focus().map_err(|error| error.to_string())?;
        }
        return Ok(());
    }

    open_overlay_window(app)
}

pub fn overlay_visibility_status(app: &AppHandle) -> Result<OverlayVisibilityStatus, String> {
    if let Some(window) = app.get_webview_window("overlay") {
        return Ok(OverlayVisibilityStatus {
            exists: true,
            visible: window.is_visible().map_err(|error| error.to_string())?,
            always_on_top: true,
            opacity: current_overlay_opacity(),
        });
    }

    Ok(OverlayVisibilityStatus {
        exists: false,
        visible: false,
        always_on_top: false,
        opacity: current_overlay_opacity(),
    })
}

#[tauri::command]
pub fn set_overlay_opacity(app: AppHandle, opacity: f64) -> Result<(), String> {
    let opacity = opacity.clamp(0.3, 1.0);
    OVERLAY_OPACITY_BITS.store(opacity.to_bits(), Ordering::Relaxed);

    if let Some(window) = app.get_webview_window("overlay") {
        set_window_opacity(&window, opacity)?;
    }

    Ok(())
}

fn configure_overlay_window(window: &WebviewWindow) -> Result<(), String> {
    window
        .set_always_on_top(true)
        .map_err(|error| error.to_string())?;

    apply_macos_overlay_config(window)?;
    set_window_opacity(window, current_overlay_opacity())
}

fn current_overlay_opacity() -> f64 {
    f64::from_bits(OVERLAY_OPACITY_BITS.load(Ordering::Relaxed)).clamp(0.3, 1.0)
}

#[cfg(target_os = "macos")]
fn apply_macos_overlay_config(window: &WebviewWindow) -> Result<(), String> {
    use objc2_app_kit::{
        NSFloatingWindowLevel, NSWindow, NSWindowCollectionBehavior, NSWindowSharingType,
    };

    let ns_window = window.ns_window().map_err(|error| error.to_string())?;
    let ns_window = unsafe { &*(ns_window.cast::<NSWindow>()) };

    ns_window.setSharingType(NSWindowSharingType::None);
    ns_window.setLevel(NSFloatingWindowLevel);
    ns_window.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::FullScreenAuxiliary
            | NSWindowCollectionBehavior::Transient
            | NSWindowCollectionBehavior::IgnoresCycle,
    );
    ns_window.setOpaque(false);
    ns_window.setHasShadow(true);

    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn apply_macos_overlay_config(_window: &WebviewWindow) -> Result<(), String> {
    Ok(())
}

#[cfg(target_os = "macos")]
fn set_window_opacity(window: &WebviewWindow, opacity: f64) -> Result<(), String> {
    use objc2_app_kit::NSWindow;

    let ns_window = window.ns_window().map_err(|error| error.to_string())?;
    let ns_window = unsafe { &*(ns_window.cast::<NSWindow>()) };
    ns_window.setAlphaValue(opacity);

    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn set_window_opacity(_window: &WebviewWindow, _opacity: f64) -> Result<(), String> {
    Ok(())
}
