pub mod agent;
pub mod agent_loop;
mod commands;
pub mod conversation;
mod export;
pub mod ipc;
pub mod ipc_server;
mod lifecycle;
pub mod llm;
pub mod mcp;
pub mod ritual;
mod secrets;
pub mod stt;
mod telegram;
mod usage;
pub mod voice;

use tauri::Manager;
use tauri_plugin_autostart::MacosLauncher;
#[cfg(not(debug_assertions))]
use tauri_plugin_autostart::ManagerExt;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            lifecycle::show_main(app);
        }))
        .plugin(tauri_plugin_store::Builder::new().build())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            None,
        ))
        .setup(|app| {
            #[cfg(not(debug_assertions))]
            {
                let autostart = app.autolaunch();
                if !autostart.is_enabled().unwrap_or(false) {
                    let _ = autostart.enable();
                }
            }
            lifecycle::create_tray(app.handle())?;
            export::restore_scope(app.handle());
            app.manage(commands::Pending::default());
            telegram::spawn_poller(app.handle().clone());
            ritual::spawn_scheduler(app.handle().clone());
            ipc_server::spawn(app.handle().clone());
            Ok(())
        })
        .on_window_event(lifecycle::on_window_event);

    #[cfg(debug_assertions)]
    let builder = builder.invoke_handler(tauri::generate_handler![
        agent::debug_inject,
        commands::agent_result,
        export::export_pick_folder,
        ipc_server::mcp_reload,
        ipc_server::mcp_executable,
        secrets::set_bot_token,
        secrets::clear_bot_token,
        secrets::has_bot_token,
        secrets::set_openrouter_key,
        secrets::clear_openrouter_key,
        secrets::has_openrouter_key,
        secrets::set_stt_key,
        secrets::clear_stt_key,
        secrets::has_stt_key,
        llm::llm_models,
        llm::llm_test,
        ritual::ritual_reschedule,
        ritual::ritual_send_now,
        usage::usage_summary,
    ]);
    #[cfg(not(debug_assertions))]
    let builder = builder.invoke_handler(tauri::generate_handler![
        commands::agent_result,
        export::export_pick_folder,
        ipc_server::mcp_reload,
        ipc_server::mcp_executable,
        secrets::set_bot_token,
        secrets::clear_bot_token,
        secrets::has_bot_token,
        secrets::set_openrouter_key,
        secrets::clear_openrouter_key,
        secrets::has_openrouter_key,
        secrets::set_stt_key,
        secrets::clear_stt_key,
        secrets::has_stt_key,
        llm::llm_models,
        llm::llm_test,
        ritual::ritual_reschedule,
        ritual::ritual_send_now,
        usage::usage_summary,
    ]);

    builder
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o ConfereAí");
}
