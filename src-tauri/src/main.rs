#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod engine;
mod model;
mod store;
use model::*;
use std::{fs, path::PathBuf, process::Command, sync::atomic::Ordering};
use store::*;
use tauri::{Manager, State};

#[tauri::command]
fn open_engine_releases() -> Result<(), String> {
    use std::ptr::null;
    use windows_sys::{
        core::w,
        Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
    };

    // Only the fixed upstream page is allowed. Never execute a URL from the webview.
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            w!("open"),
            w!("https://github.com/yt-dlp/yt-dlp/releases/latest"),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    if result as isize <= 32 {
        return Err(
            "无法打开浏览器，请手动访问 https://github.com/yt-dlp/yt-dlp/releases/latest".into(),
        );
    }
    Ok(())
}

#[tauri::command]
fn settings(state: State<Shared>) -> (Settings, Tools) {
    let cfg = state.store.lock().unwrap().config.clone();
    let tools = cfg.tools();
    (cfg, tools)
}
#[tauri::command]
fn save(state: State<Shared>, config: Settings) -> Result<(), String> {
    if state.probing.load(Ordering::SeqCst) {
        return Err("请先结束列表解析".into());
    }
    state
        .store
        .lock()
        .unwrap()
        .save(config)
        .map_err(|e| e.to_string())
}
#[tauri::command]
fn snapshot(state: State<Shared>) -> (Vec<Job>, String, String) {
    let db = state.store.lock().unwrap();
    (db.jobs.clone(), db.progress.clone(), db.notice.clone())
}
#[tauri::command]
fn dismiss(state: State<Shared>) {
    state.store.lock().unwrap().notice.clear()
}
#[tauri::command]
async fn choose(kind: String) -> Result<Option<PathBuf>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let d = rfd::FileDialog::new();
        match kind.as_str() {
            "root" => d.pick_folder(),
            "cookies" => d
                .add_filter("Cookie 文件", &["txt", "cookies"])
                .add_filter("全部文件", &["*"])
                .pick_file(),
            "engine" | "ffmpeg" => d.add_filter("可执行文件", &["exe"]).pick_file(),
            _ => None,
        }
    })
    .await
    .map_err(|e| e.to_string())
}
#[tauri::command]
async fn preview(
    state: State<'_, Shared>,
    author: String,
    items: String,
) -> Result<(String, PathBuf, Vec<Video>), String> {
    let shared = state.inner().clone();
    if shared.probing.swap(true, Ordering::SeqCst) {
        return Err("正在解析其他列表".into());
    }
    shared.cancel.store(false, Ordering::SeqCst);
    let result = tauri::async_runtime::spawn_blocking(move || {
        shared.search(author, items).map_err(|e| e.to_string())
    })
    .await;
    state.probing.store(false, Ordering::SeqCst);
    result.map_err(|e| e.to_string())?
}
#[tauri::command]
fn cancel_preview(state: State<Shared>) {
    state.cancel.store(true, Ordering::SeqCst)
}
#[tauri::command]
fn enqueue(state: State<Shared>, ids: Vec<String>) -> Result<usize, String> {
    let count = state
        .store
        .lock()
        .unwrap()
        .add(ids)
        .map_err(|e| e.to_string())?;
    state.wake.send(()).map_err(|_| "下载线程已退出")?;
    Ok(count)
}
#[tauri::command]
fn control(state: State<Shared>, key: i64, action: String) -> Result<(), String> {
    state
        .store
        .lock()
        .unwrap()
        .action(key, &action)
        .map_err(|e| e.to_string())?;
    if action == "resume" {
        state.wake.send(()).map_err(|_| "下载线程已退出")?;
    }
    Ok(())
}
#[tauri::command]
async fn folder(state: State<'_, Shared>, key: i64, export_files: bool) -> Result<(), String> {
    let (dir, rows) = {
        let db = state.store.lock().unwrap();
        let dir = if key == 0 {
            PathBuf::from(&db.config.root)
        } else {
            db.jobs
                .iter()
                .find(|j| j.key == key)
                .ok_or("找不到任务")?
                .dir
                .clone()
        };
        let rows = if export_files {
            db.completed(&dir)
        } else {
            vec![]
        };
        (dir, rows)
    };
    tauri::async_runtime::spawn_blocking(move || -> Res<()> {
        if export_files {
            export(&dir, rows)?;
        } else {
            if key == 0 {
                fs::create_dir_all(&dir)?
            }
            if !dir.is_dir() {
                return Err("目录不存在，请核对保存路径".into());
            }
            Command::new("explorer.exe").arg(dir).spawn()?;
        }
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}
// Keep the existing library and its single-instance lock together on upgrade.
fn library_dir(current: PathBuf) -> std::io::Result<PathBuf> {
    if !current.join("library.sqlite").try_exists()? {
        for previous in [
            "local.pronhub-download-desktop",
            "local.streamshelf.desktop",
        ] {
            let legacy = current.with_file_name(previous);
            if legacy.join("library.sqlite").try_exists()? {
                return Ok(legacy);
            }
        }
    }
    Ok(current)
}

fn main() {
    let result = tauri::Builder::default()
        .setup(|app| {
            let data = library_dir(app.path().app_local_data_dir()?)?;
            fs::create_dir_all(&data)?;
            let lock = fs::File::options()
                .read(true)
                .write(true)
                .create(true)
                .truncate(false)
                .open(data.join("running.lock"))?;
            lock.try_lock()
                .map_err(|_| concat!(env!("CARGO_PKG_NAME"), " 已在运行，请切换到已打开的窗口"))?;
            app.manage(lock);
            let db = rusqlite::Connection::open(data.join("library.sqlite"))?;
            let store = Store::open(db, app.path().download_dir()?.join(env!("CARGO_PKG_NAME")))
                .map_err(|e| e.to_string())?;
            app.manage(AppState::start(store));
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let Some(state) = window.try_state::<Shared>() else {
                    return;
                };
                let busy = || {
                    state.probing.load(Ordering::SeqCst)
                        || state.store.lock().unwrap().jobs.iter().any(|j| {
                            matches!(j.status.as_str(), "running" | "pausing" | "canceling")
                        })
                };
                // Let the worker release the downloader, temporary cookie copy and job handle.
                state.closing.store(true, Ordering::SeqCst);
                state.cancel.store(true, Ordering::SeqCst);
                if busy() {
                    api.prevent_close();
                    let win = window.clone();
                    std::thread::spawn(move || {
                        let state = win.state::<Shared>();
                        for _ in 0..60 {
                            if !state.probing.load(Ordering::SeqCst)
                                && !state.store.lock().unwrap().jobs.iter().any(|j| {
                                    matches!(j.status.as_str(), "running" | "pausing" | "canceling")
                                })
                            {
                                break;
                            }
                            std::thread::sleep(std::time::Duration::from_millis(50));
                        }
                        let _ = win.destroy();
                    });
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            open_engine_releases,
            settings,
            save,
            snapshot,
            dismiss,
            choose,
            preview,
            cancel_preview,
            enqueue,
            control,
            folder
        ])
        .run(tauri::generate_context!());
    if let Err(e) = result {
        rfd::MessageDialog::new()
            .set_title(env!("CARGO_PKG_NAME"))
            .set_description(e.to_string())
            .set_level(rfd::MessageLevel::Error)
            .show();
    }
}

#[test]
fn library_location_on_upgrade() -> std::io::Result<()> {
    let tmp = tempfile::tempdir()?;
    let current = tmp.path().join("local.pornhub-download-desktop");
    let previous = tmp.path().join("local.pronhub-download-desktop");
    let legacy = tmp.path().join("local.streamshelf.desktop");
    assert_eq!(library_dir(current.clone())?, current);
    fs::create_dir(&legacy)?;
    fs::write(legacy.join("library.sqlite"), [])?;
    assert_eq!(library_dir(current.clone())?, legacy);
    fs::create_dir(&previous)?;
    fs::write(previous.join("library.sqlite"), [])?;
    assert_eq!(library_dir(current.clone())?, previous);
    fs::create_dir(&current)?;
    fs::write(current.join("library.sqlite"), [])?;
    assert_eq!(library_dir(current.clone())?, current);
    Ok(())
}
