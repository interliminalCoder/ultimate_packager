mod db;
mod downloader;

use db::Database;
use downloader::{Aria2Manager, Aria2Process, Aria2Status, IntegrityResult};
use std::sync::Mutex;
use tauri::{Manager, State};

struct AppState {
    db: Database,
    aria2: Aria2Manager,
    aria2_process: Mutex<Option<Aria2Process>>,
}

#[tauri::command]
fn get_plataformas(state: State<AppState>) -> Result<Vec<db::Plataforma>, String> {
    state.db.get_plataformas().map_err(|e| e.to_string())
}

#[tauri::command]
fn get_juegos(
    state: State<AppState>,
    plataforma_id: Option<i64>,
    busqueda: Option<String>,
) -> Result<Vec<db::JuegoConPlataforma>, String> {
    state
        .db
        .get_juegos(plataforma_id, busqueda)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_juego_detalle(
    state: State<AppState>,
    juego_id: i64,
) -> Result<(db::JuegoConPlataforma, Vec<db::Rom>), String> {
    state
        .db
        .get_juego_detalle(juego_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_fuentes(state: State<AppState>, rom_id: i64) -> Result<Vec<db::Fuente>, String> {
    state.db.get_fuentes(rom_id).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_imagenes(state: State<AppState>, juego_id: i64) -> Result<Vec<db::Imagen>, String> {
    state.db.get_imagenes(juego_id).map_err(|e| e.to_string())
}

#[tauri::command]
fn check_aria2(state: State<AppState>) -> Aria2Status {
    state.aria2.check_health()
}

#[tauri::command]
fn start_download(
    state: State<AppState>,
    url: String,
    filename: String,
) -> Result<String, String> {
    state.aria2.add_uri(&url, &filename)
}

#[tauri::command]
fn get_download_status(
    state: State<AppState>,
    gid: String,
) -> Result<downloader::DownloadInfo, String> {
    state.aria2.tell_status(&gid)
}

#[tauri::command]
fn pause_download(state: State<AppState>, gid: String) -> Result<(), String> {
    state.aria2.pause(&gid)
}

#[tauri::command]
fn resume_download(state: State<AppState>, gid: String) -> Result<(), String> {
    state.aria2.unpause(&gid)
}

#[tauri::command]
fn cancel_download(state: State<AppState>, gid: String) -> Result<(), String> {
    state.aria2.remove(&gid)
}

#[tauri::command]
fn get_active_downloads(state: State<AppState>) -> Vec<downloader::DownloadInfo> {
    state.aria2.cleanup_old_downloads();
    state.aria2.get_active_downloads()
}

#[tauri::command]
fn verify_integrity(
    path: String,
    expected_md5: Option<String>,
) -> Result<IntegrityResult, String> {
    downloader::verify_file_integrity(&path, expected_md5.as_deref())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .setup(|app| {
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }

            let app_data_dir = app
                .path()
                .app_data_dir()
                .expect("failed to get app data dir");

            let db = Database::new(app_data_dir).expect("failed to initialize database");

            let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
            let download_dir = format!("{}/Descargas/ultimate_packager", home);
            std::fs::create_dir_all(&download_dir).ok();

            let aria2 = Aria2Manager::new(&download_dir);

            let aria2_process = match Aria2Process::start(&download_dir) {
                Ok(p) => {
                    log::info!("aria2c started successfully");
                    Some(p)
                }
                Err(e) => {
                    log::warn!("aria2c not available: {}", e);
                    None
                }
            };

            app.manage(AppState {
                db,
                aria2,
                aria2_process: Mutex::new(aria2_process),
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_plataformas,
            get_juegos,
            get_juego_detalle,
            get_fuentes,
            get_imagenes,
            check_aria2,
            start_download,
            get_download_status,
            pause_download,
            resume_download,
            cancel_download,
            get_active_downloads,
            verify_integrity,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
