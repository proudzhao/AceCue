use serde::Serialize;
use std::sync::Mutex;
use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

#[derive(Debug, Clone, Serialize)]
pub struct ShortcutBinding {
    pub action: String,
    pub accelerator: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct ShortcutStatus {
    pub registered: Vec<ShortcutBinding>,
    pub failures: Vec<String>,
}

#[derive(Default)]
pub struct ShortcutRegistry {
    status: Mutex<ShortcutStatus>,
}

impl ShortcutRegistry {
    fn replace_status(&self, status: ShortcutStatus) {
        if let Ok(mut current) = self.status.lock() {
            *current = status;
        }
    }

    fn status(&self) -> ShortcutStatus {
        self.status
            .lock()
            .map(|status| status.clone())
            .unwrap_or_default()
    }
}

#[tauri::command]
pub fn get_global_shortcut_status(registry: tauri::State<'_, ShortcutRegistry>) -> ShortcutStatus {
    registry.status()
}

pub fn register_global_shortcuts(app: &AppHandle) {
    let mut status = ShortcutStatus::default();
    let manager = app.global_shortcut();

    for binding in shortcut_bindings() {
        match manager.register(binding.shortcut) {
            Ok(()) => status.registered.push(binding.public),
            Err(error) => status.failures.push(format!(
                "{} ({}) failed: {error}",
                binding.public.action, binding.public.accelerator
            )),
        }
    }

    app.state::<ShortcutRegistry>().replace_status(status);
}

pub fn plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, shortcut, event| {
            if event.state() != ShortcutState::Pressed {
                return;
            }

            if let Some(action) = action_for_shortcut(shortcut) {
                handle_shortcut(app.clone(), action);
            }
        })
        .build()
}

fn handle_shortcut(app: AppHandle, action: ShortcutAction) {
    match action {
        ShortcutAction::ToggleOverlay => {
            if let Err(error) = crate::window::toggle_overlay_window(app) {
                eprintln!("global shortcut toggle overlay failed: {error}");
            }
        }
        ShortcutAction::ToggleTriggerPause => {
            tauri::async_runtime::spawn(async move {
                if let Err(error) = crate::session::toggle_trigger_from_shortcut(app).await {
                    eprintln!("global shortcut toggle trigger failed: {error}");
                }
            });
        }
        ShortcutAction::RerunAnswer => {
            tauri::async_runtime::spawn(async move {
                if let Err(error) = crate::session::rerun_answer_from_shortcut(app).await {
                    eprintln!("global shortcut rerun answer failed: {error}");
                }
            });
        }
        ShortcutAction::EmergencyHide => {
            tauri::async_runtime::spawn(async move {
                if let Err(error) = crate::window::emergency_hide_overlay(app, true).await {
                    eprintln!("global shortcut emergency hide failed: {error}");
                }
            });
        }
    }
}

fn action_for_shortcut(shortcut: &Shortcut) -> Option<ShortcutAction> {
    shortcut_bindings()
        .into_iter()
        .find(|binding| binding.shortcut == *shortcut)
        .map(|binding| binding.action)
}

fn shortcut_bindings() -> Vec<ShortcutDefinition> {
    vec![
        ShortcutDefinition::new(
            ShortcutAction::ToggleOverlay,
            shortcut(Code::KeyO),
            "CmdOrCtrl+Shift+O",
            "Show / hide overlay",
        ),
        ShortcutDefinition::new(
            ShortcutAction::ToggleTriggerPause,
            shortcut(Code::KeyP),
            "CmdOrCtrl+Shift+P",
            "Pause / resume trigger",
        ),
        ShortcutDefinition::new(
            ShortcutAction::RerunAnswer,
            shortcut(Code::KeyR),
            "CmdOrCtrl+Shift+R",
            "Rerun answer",
        ),
        ShortcutDefinition::new(
            ShortcutAction::EmergencyHide,
            shortcut(Code::KeyH),
            "CmdOrCtrl+Shift+H",
            "Emergency hide overlay and pause trigger",
        ),
    ]
}

#[cfg(target_os = "macos")]
fn shortcut(code: Code) -> Shortcut {
    Shortcut::new(Some(Modifiers::SUPER | Modifiers::SHIFT), code)
}

#[cfg(not(target_os = "macos"))]
fn shortcut(code: Code) -> Shortcut {
    Shortcut::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), code)
}

struct ShortcutDefinition {
    action: ShortcutAction,
    shortcut: Shortcut,
    public: ShortcutBinding,
}

impl ShortcutDefinition {
    fn new(
        action: ShortcutAction,
        shortcut: Shortcut,
        accelerator: &str,
        description: &str,
    ) -> Self {
        Self {
            action,
            shortcut,
            public: ShortcutBinding {
                action: action.as_str().to_string(),
                accelerator: accelerator.to_string(),
                description: description.to_string(),
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ShortcutAction {
    ToggleOverlay,
    ToggleTriggerPause,
    RerunAnswer,
    EmergencyHide,
}

impl ShortcutAction {
    fn as_str(self) -> &'static str {
        match self {
            Self::ToggleOverlay => "toggle_overlay",
            Self::ToggleTriggerPause => "toggle_trigger_pause",
            Self::RerunAnswer => "rerun_answer",
            Self::EmergencyHide => "emergency_hide",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{action_for_shortcut, shortcut, shortcut_bindings, Code, ShortcutAction};

    #[test]
    fn shortcut_bindings_have_unique_actions_and_accelerators() {
        let bindings = shortcut_bindings();
        let mut actions = bindings
            .iter()
            .map(|binding| binding.public.action.as_str())
            .collect::<Vec<_>>();
        actions.sort_unstable();
        actions.dedup();

        let mut accelerators = bindings
            .iter()
            .map(|binding| binding.public.accelerator.as_str())
            .collect::<Vec<_>>();
        accelerators.sort_unstable();
        accelerators.dedup();

        assert_eq!(bindings.len(), 4);
        assert_eq!(actions.len(), bindings.len());
        assert_eq!(accelerators.len(), bindings.len());
    }

    #[test]
    fn shortcut_lookup_maps_registered_shortcut_to_action() {
        assert_eq!(
            action_for_shortcut(&shortcut(Code::KeyH)),
            Some(ShortcutAction::EmergencyHide)
        );
    }
}
