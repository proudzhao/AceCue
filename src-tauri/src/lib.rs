mod asr;
mod audio;
mod config;
mod events;
mod history;
mod keychain;
mod llm;
mod onboarding;
mod prompt;
mod session;
mod shortcuts;
mod storage;
mod window;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            audio::commands::list_audio_input_devices,
            audio::commands::record_microphone_debug,
            audio::commands::test_microphone_stream,
            audio::commands::test_system_audio_stream,
            asr::commands::start_fun_asr_debug_file,
            asr::commands::start_mock_asr_stream,
            config::get_interview_config,
            config::update_interview_config,
            events::ping,
            events::emit_test_event,
            history::commands::list_history_sessions,
            history::commands::get_history_session,
            history::commands::list_transcripts,
            history::commands::list_answers,
            history::commands::get_history_detail,
            history::commands::export_history_markdown,
            history::commands::rename_history_session,
            history::commands::delete_history_session,
            onboarding::get_onboarding_state,
            onboarding::complete_onboarding,
            llm::commands::start_deepseek_llm_stream,
            llm::commands::start_mock_llm_stream,
            session::commands::get_session_state,
            session::commands::start_session,
            session::commands::stop_session,
            session::commands::pause_trigger,
            session::commands::resume_trigger,
            session::commands::get_trigger_state,
            session::commands::rerun_answer,
            shortcuts::get_global_shortcut_status,
            keychain::get_keychain_status,
            keychain::save_keychain_dashscope,
            keychain::save_keychain_deepseek,
            keychain::delete_keychain_dashscope,
            keychain::delete_keychain_deepseek,
            keychain::validate_dashscope_key_format,
            keychain::validate_deepseek_key_format,
            keychain::test_dashscope_connectivity,
            keychain::test_deepseek_connectivity,
            storage::get_storage_status,
            storage::initialize_storage,
            storage::delete_storage_database_key,
            window::open_overlay_window,
            window::hide_overlay_window,
            window::get_overlay_visibility,
            window::emergency_hide_overlay,
            window::set_overlay_opacity
        ])
        .plugin(shortcuts::plugin())
        .manage(session::SessionManager::default())
        .manage(config::InterviewConfigStore::default())
        .manage(shortcuts::ShortcutRegistry::default())
        .setup(|app| {
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }
            shortcuts::register_global_shortcuts(app.handle());
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
