#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::error::Error;

use core_rust::CoreEngine;
use tauri::Manager;
use tokio::net::TcpListener;

const ENGINE_ADDR: &str = "127.0.0.1:8787";

/// Menjalankan router `core-http` di dalam proses aplikasi.
///
/// Port dibuka lebih dulu: bila sudah dipakai, berarti `core-http` berjalan terpisah dan
/// aplikasi memakainya, tanpa membuka basis data yang sama dari dua proses.
fn start_engine(app: &tauri::App) -> Result<(), Box<dyn Error>> {
    let listener = match tauri::async_runtime::block_on(TcpListener::bind(ENGINE_ADDR)) {
        Ok(listener) => listener,
        Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => {
            eprintln!("{ENGINE_ADDR} sudah dipakai, memakai engine yang sedang berjalan");
            return Ok(());
        }
        Err(e) => return Err(e.into()),
    };

    let data_dir = match std::env::var("CORE_DATA_DIR") {
        Ok(dir) => dir,
        Err(_) => app
            .path()
            .app_local_data_dir()?
            .join("core_data")
            .to_string_lossy()
            .into_owned(),
    };
    let router = core_http::build_router(CoreEngine::new(data_dir)?);

    tauri::async_runtime::spawn(async move {
        if let Err(e) = axum::serve(listener, router).await {
            eprintln!("engine berhenti: {e}");
        }
    });
    Ok(())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| start_engine(app))
        .run(tauri::generate_context!())
        .expect("aplikasi gagal dijalankan");
}
