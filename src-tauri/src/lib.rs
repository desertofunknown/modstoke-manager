//! Modstoke Manager's code. Without the `app` feature only the native package code is built,
//! for the modstoke-native command-line tool.
#![cfg_attr(not(feature = "app"), allow(dead_code, unused_imports))]

mod admin_paths;
#[cfg(feature = "app")]
mod admin_permissions;
#[cfg(feature = "app")]
mod client_admission;
#[cfg(feature = "app")]
mod downloads;
#[cfg(feature = "app")]
mod game_log;
#[cfg(feature = "app")]
mod game_skin;
#[cfg(feature = "app")]
mod game_store;
#[cfg(feature = "app")]
mod games;
#[cfg(feature = "app")]
mod gps5;
mod hashing;
pub mod headless;
#[cfg(feature = "app")]
mod installation_profiles;
#[cfg(feature = "app")]
mod loader_console;
mod loader_package;
#[cfg(feature = "app")]
mod manager_update;
#[cfg(feature = "app")]
mod mod_packs;
mod mod_profile;
mod mod_update;
mod modstoke_home;
mod native_inventory;
mod native_root;
#[cfg(feature = "app")]
mod nexus;
#[cfg(feature = "app")]
mod nexus_auth;
#[cfg(feature = "app")]
mod notices;
#[cfg(feature = "app")]
mod rounds;
mod safe_fs;
#[cfg(feature = "app")]
mod server;
#[cfg(feature = "app")]
mod steam;
#[cfg(feature = "app")]
mod system;
#[cfg(feature = "app")]
mod vortex;

#[cfg(feature = "app")]
use tauri::Manager;

// Only archives the Manager downloaded itself go through here; local packages have their own commands.
#[cfg(feature = "app")]
#[tauri::command(async)]
fn unzip_handler(app: tauri::AppHandle, source: String, destination: String) -> Result<(), String> {
    let archive =
        std::fs::canonicalize(&source).map_err(|_| "The downloaded archive is unavailable.")?;
    let downloads =
        std::fs::canonicalize(downloads::folder(&app)?).map_err(|error| error.to_string())?;
    if archive.parent() != Some(downloads.as_path()) || !archive.is_file() {
        return Err("Only archives the Manager downloaded can be installed this way.".into());
    }
    mod_update::install_zip_archive(archive.to_string_lossy().into_owned(), destination)
}

// The window starts hidden. It is sized for its monitor before it appears and shown once the page has
// loaded, so it never sits empty or jumps to a new size.
#[cfg(feature = "app")]
fn fit_to_monitor(window: &tauri::WebviewWindow) -> tauri::Result<()> {
    let Some(monitor) = window.current_monitor()?.or(window.primary_monitor()?) else {
        return Ok(());
    };
    let area = monitor
        .work_area()
        .size
        .to_logical::<f64>(monitor.scale_factor());
    let min_width = 980f64.min((area.width - 24.0).max(760.0));
    let min_height = 680f64.min((area.height - 24.0).max(600.0));
    let max_width = min_width.max(1920f64.min(area.width - 16.0));
    let max_height = min_height.max(1240f64.min(area.height - 16.0));
    window.set_min_size(Some(tauri::LogicalSize::new(
        min_width.round(),
        min_height.round(),
    )))?;
    window.set_size(tauri::LogicalSize::new(
        (area.width * 0.9).clamp(min_width, max_width).round(),
        (area.height * 0.94).clamp(min_height, max_height).round(),
    ))?;
    window.center()
}

#[cfg(feature = "app")]
pub fn run() {
    manager_update::finish_update();
    // Libraries loaded later by name follow the same rule as the exe's own imports.
    unsafe {
        use windows::Win32::System::LibraryLoader::{
            SetDefaultDllDirectories, LOAD_LIBRARY_FLAGS, LOAD_LIBRARY_SEARCH_SYSTEM32,
            LOAD_LIBRARY_SEARCH_USER_DIRS,
        };
        SetDefaultDllDirectories(LOAD_LIBRARY_FLAGS(
            LOAD_LIBRARY_SEARCH_SYSTEM32.0 | LOAD_LIBRARY_SEARCH_USER_DIRS.0,
        ));
    }
    tauri::Builder::default()
        .manage(server::directory::PendingJoin::default())
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
            server::directory::receive_arguments(app, &args);
            nexus_auth::receive_arguments(app, &args);
        }))
        .plugin(tauri_plugin_deep_link::init())
        .setup(|app| {
            let args: Vec<String> = std::env::args_os()
                .map(|arg| arg.to_string_lossy().into_owned())
                .collect();
            nexus_auth::remember_app(app.handle());
            server::directory::receive_arguments(app.handle(), &args);
            nexus_auth::receive_arguments(app.handle(), &args);
            // The installer registers modstoke:// for installed copies. Portable and development
            // builds register it here, so the Nexus Mods sign-in and join links reach them too.
            #[cfg(windows)]
            {
                use tauri_plugin_deep_link::DeepLinkExt;
                let _ = app.deep_link().register_all();
            }
            if let Some(window) = app.get_webview_window("main") {
                let _ = fit_to_monitor(&window);
                // Shown anyway if the page never reports that it loaded.
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_secs(5));
                    if !window.is_visible().unwrap_or(true) {
                        let _ = window.show();
                    }
                });
            }
            Ok(())
        })
        .on_page_load(|webview, payload| {
            if payload.event() == tauri::webview::PageLoadEvent::Finished {
                let _ = webview.window().show();
            }
        })
        .register_asynchronous_uri_scheme_protocol("gameskin", game_skin::serve)
        .register_asynchronous_uri_scheme_protocol("gameart", games::serve_art)
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_http::init())
        .plugin(tauri_plugin_shell::init())
        .invoke_handler(tauri::generate_handler![
            server::directory::list_community_servers,
            server::directory::get_community_server,
            server::directory::get_community_server_history,
            server::directory::take_pending_community_join,
            server::directory::join_community_server,
            unzip_handler,
            downloads::download_to_cache,
            steam::launch_game_through_steam,
            modstoke_home::read_modstoke_home,
            modstoke_home::move_modstoke_home,
            modstoke_home::move_modstoke_back,
            modstoke_home::launch_game_from_home,
            modstoke_home::loader_file_sha256,
            system::open_folder,
            mod_profile::read_mod_profile,
            mod_profile::check_player_launch_ready,
            mod_profile::write_mod_profile,
            mod_profile::apply_mod_profile_package,
            mod_profile::rollback_mod_profile,
            mod_profile::discard_mod_profile_rollback,
            mod_profile::native_local::inspect_native_package,
            mod_profile::native_local::install_native_package,
            mod_profile::native_pack::parse_native_pack,
            mod_profile::native_pack::prepare_native_pack,
            mod_profile::native_pack_install::inspect_native_pack_install,
            mod_profile::native_pack_install::install_native_pack,
            mod_profile::store::check_store,
            mod_profile::store::read_store_updates,
            mod_profile::store::install_store,
            mod_profile::store::store_loader_channel,
            manager_update::check_manager_update,
            manager_update::update_manager,
            installation_profiles::read_installation_profiles,
            installation_profiles::inspect_installation_target,
            installation_profiles::write_installation_profiles,
            native_inventory::read_native_mod_inventory,
            games::read_games,
            games::read_running_games,
            games::set_game_location,
            games::install_game,
            game_log::read_game_log,
            game_log::read_game_console,
            game_log::submit_game_command,
            game_store::read_game_store,
            game_store::install_from_store,
            game_store::remove_from_store,
            mod_packs::read_mod_packs,
            mod_packs::save_mod_pack,
            mod_packs::add_mod_pack,
            mod_packs::remove_mod_pack,
            mod_packs::use_mod_pack,
            mod_packs::turn_on_mods,
            notices::show_notice,
            gps5::read_gps5,
            gps5::set_gps5_mods,
            gps5::remove_gps5_mod,
            gps5::inspect_gps5_package,
            gps5::install_gps5_package,
            gps5::read_gps5_settings,
            gps5::set_gps5_setting,
            gps5::move_gps5_mods,
            gps5::launch_gps5,
            rounds::read_rounds,
            rounds::set_rounds_mod,
            rounds::add_rounds_mod,
            rounds::remove_rounds_mod,
            rounds::move_rounds_mods,
            rounds::launch_rounds,
            server::requirements::parse_server_requirements,
            client_admission::read_client_admission,
            client_admission::write_client_admission,
            admin_permissions::read_admin_permissions,
            admin_permissions::check_admin_permissions,
            admin_permissions::write_admin_permissions,
            loader_console::read_loader_console,
            loader_console::submit_loader_console,
            game_skin::read_game_skin,
            server::launch::read_server_launch,
            server::launch::write_server_launch,
            server::launch::write_server_capacity,
            server::launch::write_server_identity,
            server::launch::write_server_log_files,
            server::launch::write_server_game_settings,
            server::game_settings::read_server_game_settings,
            server::launch::launch_dedicated_server,
            server::launch::stop_dedicated_server,
            server::console::read_server_console,
            server::world::read_server_world,
            server::world::create_server_world_backup,
            server::world_restore::restore_server_world_backup,
            server::world_restore::recover_server_world_restore,
            loader_package::inspect_openacai_loader_zip,
            steam::get_steam_path,
            system::is_dotnet11_installed,
            nexus::nexus_get_session,
            nexus_auth::nexus_begin_sign_in,
            nexus_auth::nexus_finish_sign_in,
            nexus_auth::nexus_sign_out,
            nexus::nexus_fetch_sotf_mods,
            nexus::nexus_fetch_sotf_mods_graphql,
            nexus::nexus_fetch_sotf_game_info,
            nexus::nexus_fetch_mod_details,
            nexus::nexus_fetch_mod_files,
            nexus::nexus_fetch_file_dependencies,
            nexus::nexus_fetch_mod_changelogs,
            nexus::nexus_fetch_user_endorsements,
            nexus::nexus_fetch_user_tracked_mods,
            nexus::nexus_endorse_sotf_mod,
            nexus::nexus_track_sotf_mod,
            nexus::nexus_untrack_sotf_mod,
            system::sha256_file
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
