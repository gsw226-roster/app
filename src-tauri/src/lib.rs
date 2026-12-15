pub mod accounts;
pub mod autostart;
pub mod collect;
pub mod config;
pub mod crew;
pub mod local;
pub mod model;
pub mod notch;
pub mod notify;
pub mod paseo;
pub mod statusline;
pub mod sync;

use config::AppConfig;
use model::{Host, Snapshot};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WindowEvent};
use tauri_plugin_notification::NotificationExt;

struct Shared {
    cfg: Arc<RwLock<AppConfig>>,
    snapshot: Arc<Mutex<Snapshot>>,
    activity: Arc<collect::Activity>,
}

/// Event carrying a `Snapshot`, sent to every window only when its content changed.
pub const SNAPSHOT_EVENT: &str = "snapshot";

#[tauri::command]
fn get_snapshot(s: State<Shared>) -> Snapshot {
    s.snapshot.lock().unwrap().clone()
}

#[tauri::command]
fn get_config(s: State<Shared>) -> AppConfig {
    s.cfg.read().unwrap().clone()
}

#[tauri::command]
fn set_config(app: AppHandle, s: State<Shared>, cfg: AppConfig) -> Result<(), String> {
    config::save(&cfg).map_err(|e| e.to_string())?;
    *s.cfg.write().unwrap() = cfg;
    notch::wake(&app);
    Ok(())
}

/// The main window's page became visible or hidden (minimized, covered, closed).
#[tauri::command]
fn set_visible(s: State<Shared>, visible: bool) {
    s.activity.set_visible(visible);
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

#[tauri::command]
fn accounts_list() -> Vec<accounts::AccountInfo> {
    accounts::list(&config::home(), &config::data_dir())
}

#[tauri::command]
fn accounts_preview(req: accounts::Request) -> Result<accounts::Plan, String> {
    accounts::preview(req, &config::home(), &config::data_dir())
}

/// The only command that writes account folders or `~/.paseo/config.json`; it needs the plan
/// the user confirmed. Paseo re-reads its config only after such a confirmed provider change.
#[tauri::command]
fn accounts_apply(s: State<Shared>, plan: accounts::Plan) -> Result<String, String> {
    let msg = accounts::apply(&plan, &config::home(), &config::data_dir())?;
    if !matches!(plan.request, accounts::Request::RegisterProvider { .. } | accounts::Request::UnregisterProvider { .. }) {
        return Ok(msg);
    }
    let cfg = s.cfg.read().unwrap().clone();
    let reload = cfg
        .hosts
        .iter()
        .find(|h| h.local)
        .ok_or_else(|| "이 컴퓨터 연결 정보가 없습니다".to_string())
        .and_then(collect::endpoint)
        .and_then(|ep| paseo::run(&cfg.paseo_bin, &ep, &paseo::PaseoCmd::Reload, Duration::from_secs(15)));
    Ok(match reload {
        Ok(_) => format!("{msg} Paseo가 설정을 다시 읽었습니다."),
        Err(e) => format!("{msg} Paseo가 설정을 다시 읽지 못했습니다: {e}"),
    })
}

#[tauri::command]
fn account_launch(label: String) -> Result<(), String> {
    accounts::launch(&label, &config::home())
}

#[tauri::command]
fn crew_preview(req: crew::Request) -> Result<crew::Plan, String> {
    crew::preview(req, &config::home())
}

/// The only command that writes `~/.claude/agents/roster/`; it needs the plan the user confirmed.
#[tauri::command]
fn crew_apply(plan: crew::Plan) -> Result<String, String> {
    crew::apply(&plan, &config::home())
}

#[tauri::command]
fn autostart_status() -> autostart::Status {
    autostart::status()
}

#[tauri::command]
fn autostart_set(enabled: bool) -> Result<autostart::Status, String> {
    autostart::set(enabled)
}

#[tauri::command]
fn open_main(app: AppHandle) {
    show_main(&app);
}

fn show_main(app: &AppHandle) {
    app.state::<Shared>().activity.set_visible(true);
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// Tray (menu bar on macOS) icon: the only way to quit, since closing the window only hides it.
fn build_tray(app: &tauri::App) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "열기", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "종료", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &quit])?;
    let mut tray = TrayIconBuilder::with_id("main")
        .tooltip("roster")
        .menu(&menu)
        // Windows opens the window on left click; macOS menu bar items show their menu.
        .show_menu_on_left_click(cfg!(target_os = "macos"))
        .on_menu_event(|app, e| match e.id.as_ref() {
            "open" => show_main(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                show_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

/// Error text of a host that has not been polled yet.
pub const PLACEHOLDER: &str = "확인 중";

fn placeholder(h: &config::HostConfig) -> Host {
    Host { id: h.id.clone(), label: h.label.clone(), connected: false, error: Some(PLACEHOLDER.into()), local: h.local, sessions: vec![] }
}

/// Git sync on its own thread so a slow pull or push never delays the collectors.
fn start_sync(cfg: Arc<RwLock<AppConfig>>, snapshot: Arc<Mutex<Snapshot>>, remote: Arc<Mutex<Vec<(String, sync::HostFile)>>>) {
    std::thread::spawn(move || loop {
        let c = cfg.read().unwrap().clone();
        if let (true, Some(local)) = (c.sync.enabled, c.hosts.iter().find(|h| h.local)) {
            let repo = config::expand_tilde(&c.sync.repo);
            let snap = snapshot.lock().unwrap().clone();
            if let Some(r) = sync::step(&repo, &snap, local) {
                for e in r.errors {
                    eprintln!("동기화: {e}");
                }
            }
            *remote.lock().unwrap() = sync::read_others(&repo, &local.id);
        } else {
            remote.lock().unwrap().clear();
        }
        std::thread::sleep(sync::TICK);
    });
}

fn start_collectors(app: AppHandle, cfg: Arc<RwLock<AppConfig>>, snapshot: Arc<Mutex<Snapshot>>, activity: Arc<collect::Activity>) {
    let hosts: Arc<Mutex<HashMap<String, Host>>> = Arc::default();
    let remote: Arc<Mutex<Vec<(String, sync::HostFile)>>> = Arc::default();
    start_sync(cfg.clone(), snapshot.clone(), remote.clone());
    let ids: Vec<String> = cfg.read().unwrap().hosts.iter().map(|h| h.id.clone()).collect();
    for id in ids {
        let (cfg, hosts, activity) = (cfg.clone(), hosts.clone(), activity.clone());
        std::thread::spawn(move || {
            let mut poller = collect::HostPoller::default();
            let mut shown = activity.shown.seen();
            loop {
                let c = cfg.read().unwrap().clone();
                let Some(hc) = c.hosts.iter().find(|h| h.id == id) else { return };
                let host = poller.poll(hc, &c.paseo_bin, activity.visible(), |early| {
                    hosts.lock().unwrap().insert(id.clone(), early);
                    activity.dirty.notify();
                });
                hosts.lock().unwrap().insert(id.clone(), host);
                activity.dirty.notify();
                // Showing the window cuts the wait short, so it gets fresh data at once.
                shown = activity.shown.wait(shown, poller.next_delay(activity.visible()));
            }
        });
    }
    std::thread::spawn(move || {
        let mut local = collect::LocalState::default();
        let mut notifier = notify::Notifier::default();
        let home = config::home();
        let (mut dirty, mut shown) = (activity.dirty.seen(), activity.shown.seen());
        loop {
            let c = cfg.read().unwrap().clone();
            let current: Vec<Host> = {
                let map = hosts.lock().unwrap();
                c.hosts.iter().map(|h| map.get(&h.id).cloned().unwrap_or_else(|| placeholder(h))).collect()
            };
            let visible = activity.visible();
            // A rescan right after the window appears; otherwise when due.
            let g = activity.shown.seen();
            let just_shown = g != shown;
            shown = g;
            let mut snap = collect::assemble(current, &mut local, &home, visible, just_shown);
            for n in notifier.update(&snap, &c.notify) {
                if let Err(e) = app.notification().builder().title(&n.title).body(&n.body).show() {
                    eprintln!("알림을 보내지 못했습니다: {e}");
                }
            }
            // Merged after notifying: synced data is minutes old and should not raise alerts.
            sync::merge_remote(&mut snap, &remote.lock().unwrap());
            let changed = {
                let mut cur = snapshot.lock().unwrap();
                let changed = !collect::same_content(&cur, &snap);
                *cur = snap.clone();
                changed
            };
            if changed {
                let _ = app.emit(SNAPSHOT_EVENT, &snap);
            }
            dirty = activity.dirty.wait(dirty, collect::until_rescan(&local, visible));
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
    // Login start passes `--hidden`: stay in the tray. The window is created hidden (see
    // tauri.conf.json) and shown here otherwise, so it never flashes.
    let hidden = std::env::args().any(|a| a == autostart::HIDDEN_ARG);
    let activity = Arc::new(collect::Activity::new(!hidden));
    let shared = Shared { cfg: cfg.clone(), snapshot: snapshot.clone(), activity: activity.clone() };
    let app = tauri::Builder::default()
        // Registered first: a second launch (by hand while login start already runs it) only
        // brings the running window forward, so two copies never collect and sync at once.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main(app)))
        .plugin(tauri_plugin_notification::init())
        .manage(shared)
        .setup(move |app| {
            build_tray(app)?;
            notch::start(app, cfg.clone())?;
            if !hidden {
                show_main(app.handle());
            }
            start_collectors(app.handle().clone(), cfg.clone(), snapshot.clone(), activity.clone());
            Ok(())
        })
        .on_window_event(|w, e| {
            // Closing hides; the app keeps collecting and syncing in the background.
            if let WindowEvent::CloseRequested { api, .. } = e {
                api.prevent_close();
                let _ = w.hide();
                if w.label() == "main" {
                    w.state::<Shared>().activity.set_visible(false);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            get_config,
            set_config,
            set_visible,
            open_agent,
            copy_text,
            statusline_status,
            statusline_install,
            statusline_restore,
            accounts_list,
            accounts_preview,
            accounts_apply,
            account_launch,
            crew_preview,
            crew_apply,
            autostart_status,
            autostart_set,
            open_main,
            notch::notch_set_slots,
            notch::notch_set_panel_height
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application");
    app.run(|_app, _e: RunEvent| {
        // Dock icon click with the window hidden.
        #[cfg(target_os = "macos")]
        if let RunEvent::Reopen { .. } = _e {
            show_main(_app);
        }
    });
}
