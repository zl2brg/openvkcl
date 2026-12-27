mod bands;
mod callsign;
mod cluster;
mod commands;
mod contest;
mod dxcc;
mod export;
mod geo;
mod import;
mod instance;
mod model;
mod modes;
mod multi;
mod qrz;
mod rig;
mod rotator;
mod rotator_window;
mod scp;
mod settings;
mod store;
mod tropo;

use commands::AppState;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let config_dir = app.path().app_config_dir()?;
            let instance = instance::claim(&config_dir);
            let state = AppState::new(&config_dir, &instance.files_dir);
            app.manage(instance);
            for e in state.contest_errors.lock().unwrap().iter() {
                eprintln!("contest definition error: {e}");
            }
            let (rig, rotator) = {
                let s = state.settings.lock().unwrap();
                (s.rig.clone(), s.rotator.clone())
            };
            app.manage(state);
            commands::watch_sharing(app.handle());
            app.state::<AppState>().rig.start(app.handle().clone(), rig);
            app.state::<AppState>().rotator.start(app.handle().clone(), rotator);
            // Log in to QRZ.com now, so the first call typed only waits for its lookup.
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let state = handle.state::<AppState>();
                let cfg = state.settings.lock().unwrap().qrz.clone();
                state.qrz.warm_up(&cfg, &commands::qrz_agent()).await;
            });
            let (cluster, login) = {
                let s = app.state::<AppState>().settings.lock().unwrap().clone();
                (s.cluster.clone(), commands::cluster_login(&s))
            };
            app.state::<AppState>().cluster.start(app.handle().clone(), cluster, login);
            Ok(())
        })
        .on_window_event(rotator_window::on_window_event)
        .invoke_handler(tauri::generate_handler![
            commands::list_contests,
            commands::get_settings,
            commands::save_settings,
            commands::new_log,
            commands::open_log,
            commands::close_log,
            commands::get_log,
            commands::update_setup,
            commands::check_qso,
            commands::log_qso,
            commands::update_qso,
            commands::delete_qso,
            commands::cabrillo_text,
            commands::export_cabrillo,
            commands::export_adif,
            commands::import_adif,
            commands::export_score_sheet,
            commands::rig_connect,
            commands::rig_disconnect,
            commands::rig_status,
            commands::rig_select_transverter,
            commands::rotator_connect,
            commands::rotator_disconnect,
            commands::rotator_status,
            commands::rotator_set_azimuth,
            commands::rotator_point_locator,
            commands::rotator_stop,
            commands::rotator_window_open,
            commands::rotator_window_close,
            commands::tropo_steps,
            commands::tropo_grid,
            commands::locator_center,
            commands::rig_models,
            commands::flex_discover,
            commands::serial_ports,
            commands::app_version,
            commands::hamlib_version,
            commands::scp_status,
            commands::scp_download,
            commands::scp_import,
            commands::scp_lookup,
            commands::cty_status,
            commands::cty_download,
            commands::cty_import,
            commands::code_lists,
            commands::code_list_download,
            commands::code_list_import,
            commands::qrz_test,
            commands::qrz_lookup,
            commands::cluster_connect,
            commands::cluster_status,
            commands::cluster_spots,
            commands::multi_status,
            commands::multi_join,
            commands::multi_leave,
            commands::multi_peek,
            commands::multi_discover,
            commands::multi_claim_band,
            commands::multi_discard,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                let state = app.state::<AppState>();
                state.multi.shutdown();
                state.rig.shutdown();
                state.rotator.stop(app);
                state.rotator_place.save();
            }
        });
}
