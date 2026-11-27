pub mod collect;
pub mod config;
pub mod local;
pub mod model;
pub mod notify;
pub mod paseo;
pub mod statusline;

use config::AppConfig;
use model::{Host, Snapshot};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;
use tauri::{AppHandle, State};
use tauri_plugin_notification::NotificationExt;

struct Shared {
    cfg: Arc<RwLock<AppConfig>>,
    snapshot: Arc<Mutex<Snapshot>>,
}

#[tauri::command]
fn get_snapshot(s: State<Shared>) -> Snapshot {
    s.snapshot.lock().unwrap().clone()
}

#[tauri::command]
fn get_config(s: State<Shared>) -> AppConfig {
    s.cfg.read().unwrap().clone()
}

#[tauri::command]
fn set_config(s: State<Shared>, cfg: AppConfig) -> Result<(), String> {
    config::save(&cfg).map_err(|e| e.to_string())?;
    *s.cfg.write().unwrap() = cfg;
    Ok(())
}

#[tauri::command]
fn open_agent(s: State<Shared>, host_id: String, agent_id: String) -> Result<(), String> {
    let cfg = s.cfg.read().unwrap().clone();
    let h = cfg.hosts.iter().find(|h| h.id == host_id).ok_or("알 수 없는 컴퓨터입니다")?;
    let ep = collect::endpoint(h)?;
    paseo::run(&cfg.paseo_bin, &ep, &paseo::PaseoCmd::Open(agent_id), Duration::from_secs(15)).map(|_| ())
}

#[cfg(target_os = "macos")]
fn clipboard_cmd() -> std::process::Command {
    std::process::Command::new("pbcopy")
}

#[cfg(windows)]
fn clipboard_cmd() -> std::process::Command {
    use std::os::windows::process::CommandExt;
    let mut c = std::process::Command::new("clip");
    c.creation_flags(0x0800_0000);
    c
}

#[cfg(not(any(target_os = "macos", windows)))]
fn clipboard_cmd() -> std::process::Command {
    std::process::Command::new("xclip")
}

#[tauri::command]
fn copy_text(text: String) -> Result<(), String> {
    use std::io::Write;
    let mut child = clipboard_cmd()
        .stdin(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("복사하지 못했습니다: {e}"))?;
    child.stdin.take().ok_or("복사하지 못했습니다")?.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
    child.wait().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn statusline_status() -> statusline::SwapStatus {
    statusline::status()
}

#[tauri::command]
fn statusline_install() -> Result<statusline::SwapState, String> {
    statusline::install_at(&statusline::settings_path(), &statusline::roster_command())
}

#[tauri::command]
fn statusline_restore() -> Result<bool, String> {
    statusline::restore()
}

fn placeholder(h: &config::HostConfig) -> Host {
    Host { id: h.id.clone(), label: h.label.clone(), connected: false, error: Some("확인 중".into()), local: h.local, sessions: vec![] }
}

fn start_collectors(app: AppHandle, cfg: Arc<RwLock<AppConfig>>, snapshot: Arc<Mutex<Snapshot>>) {
    let hosts: Arc<Mutex<HashMap<String, Host>>> = Arc::default();
    let ids: Vec<String> = cfg.read().unwrap().hosts.iter().map(|h| h.id.clone()).collect();
    for id in ids {
        let (cfg, hosts) = (cfg.clone(), hosts.clone());
        std::thread::spawn(move || {
            let mut poller = collect::HostPoller::default();
            loop {
                let c = cfg.read().unwrap().clone();
                let Some(hc) = c.hosts.iter().find(|h| h.id == id) else { return };
                let host = poller.poll(hc, &c.paseo_bin, |early| {
                    hosts.lock().unwrap().insert(id.clone(), early);
                });
                hosts.lock().unwrap().insert(id.clone(), host);
                std::thread::sleep(poller.next_delay());
            }
        });
    }
    std::thread::spawn(move || {
        let mut local = collect::LocalState::default();
        let mut notifier = notify::Notifier::default();
        let home = config::home();
        loop {
            let c = cfg.read().unwrap().clone();
            let current: Vec<Host> = {
                let map = hosts.lock().unwrap();
                c.hosts.iter().map(|h| map.get(&h.id).cloned().unwrap_or_else(|| placeholder(h))).collect()
            };
            let snap = collect::assemble(current, &mut local, &home);
            for n in notifier.update(&snap, &c.notify) {
                if let Err(e) = app.notification().builder().title(&n.title).body(&n.body).show() {
                    eprintln!("알림을 보내지 못했습니다: {e}");
                }
            }
            *snapshot.lock().unwrap() = snap;
            std::thread::sleep(Duration::from_secs(2));
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let cfg = Arc::new(RwLock::new(config::load()));
    let snapshot = Arc::new(Mutex::new(Snapshot {
        hosts: cfg.read().unwrap().hosts.iter().map(placeholder).collect(),
        ..Default::default()
    }));
    let shared = Shared { cfg: cfg.clone(), snapshot: snapshot.clone() };
    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .manage(shared)
        .setup(move |app| {
            start_collectors(app.handle().clone(), cfg.clone(), snapshot.clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            get_config,
            set_config,
            open_agent,
            copy_text,
            statusline_status,
            statusline_install,
            statusline_restore
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
