// Prevents an extra console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod game;

use game::{Input, World, DT, SPECS};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tauri::{Emitter, Manager, State};
use tauri_plugin_updater::UpdaterExt;

struct Shared {
    game: Mutex<World>,
    input: Mutex<Input>,
    snap: Mutex<Arc<Vec<u8>>>,
}

/// The webview polls this once per animation frame: it pushes the input it
/// accumulated since the last call and gets the whole reef back in one round trip.
#[tauri::command]
fn tick(
    state: State<'_, Arc<Shared>>,
    ax: f32,
    ay: f32,
    mx: f32,
    my: f32,
    dash: u32,
) -> tauri::ipc::Response {
    {
        let mut i = state.input.lock().unwrap();
        i.ax = ax;
        i.ay = ay;
        i.mx = mx;
        i.my = my;
        i.actions |= dash as u8;
    }
    let bytes = state.snap.lock().unwrap().clone();
    tauri::ipc::Response::new((*bytes).clone())
}

#[tauri::command]
fn meta() -> Vec<serde_json::Value> {
    SPECS
        .iter()
        .map(|s| {
            serde_json::json!({
                "tier": s.tier, "name": s.name, "en": s.en, "r": s.base_r, "note": s.note,
            })
        })
        .collect()
}

#[tauri::command]
fn set_paused(state: State<'_, Arc<Shared>>, paused: bool) {
    let mut g = state.game.lock().unwrap();
    g.paused = paused;
}

#[tauri::command]
fn reset_game(state: State<'_, Arc<Shared>>) {
    let mut g = state.game.lock().unwrap();
    g.reset();
    g.paused = false;
}

#[tauri::command]
fn app_info(app: tauri::AppHandle) -> serde_json::Value {
    let bundled = std::env::var("APPIMAGE").is_ok();
    serde_json::json!({
        "version": app.package_info().version.to_string(),
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "bundled": bundled,
    })
}

#[tauri::command]
async fn check_update(app: tauri::AppHandle) -> Result<Option<serde_json::Value>, String> {
    let updater = app.updater().map_err(|e| e.to_string())?;
    let found = updater.check().await.map_err(|e| e.to_string())?;
    Ok(found.map(|u| {
        serde_json::json!({
            "version": u.version,
            "current": u.current_version,
            "notes": u.body.unwrap_or_default(),
            "date": u.date.map(|d| d.to_string()).unwrap_or_default(),
        })
    }))
}

/// Downloads, verifies the minisign signature, swaps the AppImage and restarts.
#[tauri::command]
async fn apply_update(app: tauri::AppHandle) -> Result<String, String> {
    let updater = app.updater().map_err(|e| e.to_string())?;
    let Some(update) = updater.check().await.map_err(|e| e.to_string())? else {
        return Err("Bạn đang ở phiên bản mới nhất.".to_string());
    };
    let version = update.version.clone();
    let handle = app.clone();
    update
        .download_and_install(
            |chunk, total| {
                let _ = handle.emit(
                    "update-progress",
                    serde_json::json!({ "chunk": chunk, "total": total }),
                );
            },
            || {},
        )
        .await
        .map_err(|e| e.to_string())?;
    Ok(version)
}

fn run_sim(state: Arc<Shared>) {
    let mut last = Instant::now();
    let mut acc = 0.0f32;
    loop {
        let now = Instant::now();
        let frame = now.duration_since(last).as_secs_f32().min(0.25);
        last = now;
        acc += frame;

        let mut steps = 0;
        while acc >= DT && steps < 5 {
            let inp = {
                let mut i = state.input.lock().unwrap();
                let snapshot = *i;
                i.actions = 0;
                snapshot
            };
            {
                let mut g = state.game.lock().unwrap();
                if !g.paused {
                    g.step(DT, &inp);
                }
            }
            acc -= DT;
            steps += 1;
        }

        let bytes = state.game.lock().unwrap().snapshot_bytes();
        *state.snap.lock().unwrap() = Arc::new(bytes);

        let spent = last.elapsed().as_secs_f32();
        if spent < DT {
            std::thread::sleep(std::time::Duration::from_secs_f32(DT - spent));
        } else {
            acc = 0.0;
        }
    }
}

fn main() {
    let shared = Arc::new(Shared {
        game: Mutex::new(World::new()),
        input: Mutex::new(Input::default()),
        snap: Mutex::new(Arc::new(Vec::new())),
    });

    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(shared.clone())
        .setup(move |app| {
            let st = app.state::<Arc<Shared>>().inner().clone();
            std::thread::spawn(move || run_sim(st));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            tick,
            meta,
            set_paused,
            reset_game,
            app_info,
            check_update,
            apply_update
        ])
        .run(tauri::generate_context!())
        .expect("error while running Hungry Fish");
}
