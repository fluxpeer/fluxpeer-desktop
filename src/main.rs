// SPDX-License-Identifier: AGPL-3.0-or-later
//! fluxpeer desktop client — a pure-Rust iced GUI over the local daemon control
//! API (`fluxpeer up`, 127.0.0.1:41999 + token). WireGuard-style layout.
//!
//! Run: `FLUXPEER_DAEMON_TOKEN=$(sudo cat /etc/fluxpeer/daemon.token) cargo run -p fluxpeer-desktop`

mod i18n;
mod tray;
mod raster;
mod quit;
mod theme;
mod updater;
use i18n::{t, Lang};
use theme::{
    card_style, check_style, chip_danger_style, chip_neutral_style, chip_success_style,
    chip_warning_style, danger_btn, danger_notice_style, danger_quiet_btn, dialog_style,
    editor_style, ghost_btn, iced_theme, input_style, p as pal, pick_list_menu_style,
    pick_list_style, primary_btn, quiet_btn, row_plain, row_selected, secondary_btn,
    segment_active_btn, segment_inactive_btn, segmented_track_style, set_dark, sidebar_style,
    tip_bar_style, warn_style, ThemeMode, SIDEBAR_WIDTH,
};

use iced::widget::{button, checkbox, column, container, image, pick_list, row, scrollable, text as iced_text, text_editor, text_input, Space};
use iced::widget::text::Shaping;

/// Always use `Shaping::Advanced` (HarfBuzz + BiDi + full OS font fallback) with
/// explicit left alignment so RTL scripts like Arabic (`العربية`) shape with full
/// ligatures without flying off the right edge of `Shrink` buttons/cards in iced 0.13.
fn text<'a>(content: impl iced::widget::text::IntoFragment<'a>) -> iced::widget::Text<'a> {
    iced_text(content)
        .shaping(Shaping::Advanced)
        .align_x(iced::alignment::Horizontal::Left)
}
use iced::{Color, Element, Font, Length, Task, Theme};
use serde_json::{json, Value};

const DAEMON_ADDR: &str = "127.0.0.1:41999";

/// Which top-level pane the detail side shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Route {
    #[default]
    Networks,
    Diagnostics,
}

/// Connection mode — a friendly front for the transport-policy config flags
/// (force_relay / relay_anytls / relay_bond). Auto = the direct-first ladder.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ConnMode {
    Auto,
    AntiCensor,
    ForceRelay,
    Bonded,
}
impl ConnMode {
    const ALL: [ConnMode; 4] = [ConnMode::Auto, ConnMode::AntiCensor, ConnMode::ForceRelay, ConnMode::Bonded];
    fn from_net(n: &Net) -> ConnMode {
        if !n.force_relay {
            ConnMode::Auto
        } else if n.relay_anytls {
            ConnMode::AntiCensor
        } else if n.relay_bond {
            ConnMode::Bonded
        } else {
            ConnMode::ForceRelay
        }
    }
    /// (force_relay, relay_anytls, relay_bond)
    fn flags(self) -> (bool, bool, bool) {
        match self {
            ConnMode::Auto => (false, false, false),
            ConnMode::AntiCensor => (true, true, false),
            ConnMode::ForceRelay => (true, false, false),
            ConnMode::Bonded => (true, false, true),
        }
    }
    fn key(self) -> &'static str {
        match self {
            ConnMode::Auto => "mode_auto",
            ConnMode::AntiCensor => "mode_anticensor",
            ConnMode::ForceRelay => "mode_forcerelay",
            ConnMode::Bonded => "mode_bonded",
        }
    }
}
/// pick_list item carrying its localized label (pick_list shows items via Display).
#[derive(Clone, PartialEq)]
struct ModeItem {
    mode: ConnMode,
    label: String,
}
impl std::fmt::Display for ModeItem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.label)
    }
}

/// Resolve the daemon control token: explicit env first, then the per-user and the
/// system config-dir token files (the latter is chowned to the user by Start daemon).
fn resolve_token() -> String {
    if let Ok(t) = std::env::var("FLUXPEER_DAEMON_TOKEN") {
        return t.trim().to_string();
    }
    for p in token_paths() {
        if let Ok(t) = std::fs::read_to_string(&p) {
            let t = t.trim().to_string();
            if !t.is_empty() {
                return t;
            }
        }
    }
    String::new()
}

/// Candidate `daemon.token` locations, most-specific first.
#[allow(clippy::vec_init_then_push)] // pushes are #[cfg]-gated, so vec![] doesn't fit
fn token_paths() -> Vec<std::path::PathBuf> {
    let mut v = Vec::new();
    #[cfg(unix)]
    v.push(std::path::PathBuf::from("/etc/fluxpeer/daemon.token"));
    #[cfg(windows)]
    if let Ok(pd) = std::env::var("PROGRAMDATA") {
        v.push(std::path::PathBuf::from(format!("{pd}\\fluxpeer\\daemon.token")));
    }
    v
}

/// macOS LaunchAgent plist path for "launch desktop at login".
#[cfg(target_os = "macos")]
fn login_plist() -> Option<std::path::PathBuf> {
    let home = std::env::var("HOME").ok()?;
    Some(std::path::PathBuf::from(format!("{home}/Library/LaunchAgents/dev.fluxpeer.desktop.plist")))
}

// ---- #5 launch at login (macOS LaunchAgent) ----
#[cfg(target_os = "macos")]
fn login_at_login_enabled() -> bool {
    login_plist().map(|p| p.exists()).unwrap_or(false)
}
#[cfg(not(target_os = "macos"))]
fn login_at_login_enabled() -> bool {
    false
}

#[cfg(target_os = "macos")]
fn set_launch_at_login(on: bool) -> Result<(), String> {
    let plist = login_plist().ok_or("no HOME")?;
    if on {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let contents = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>dev.fluxpeer.desktop</string>
  <key>ProgramArguments</key><array><string>{}</string></array>
  <key>RunAtLoad</key><true/>
  <key>ProcessType</key><string>Interactive</string>
</dict>
</plist>
"#,
            exe.display()
        );
        if let Some(parent) = plist.parent() {
            std::fs::create_dir_all(parent).ok();
        }
        std::fs::write(&plist, contents).map_err(|e| format!("write plist: {e}"))?;
        let _ = std::process::Command::new("launchctl").args(["load", "-w"]).arg(&plist).status();
        Ok(())
    } else {
        let _ = std::process::Command::new("launchctl").args(["unload", "-w"]).arg(&plist).status();
        let _ = std::fs::remove_file(&plist);
        Ok(())
    }
}
#[cfg(not(target_os = "macos"))]
fn set_launch_at_login(_on: bool) -> Result<(), String> {
    Err("launch-at-login is macOS-only for now".into())
}

// ---- #1 daemon lifecycle: locate the daemon binary + start it with admin rights ----

/// Path to the `fluxpeer` daemon binary: a sibling of this desktop exe if present
/// (the packaged layout), else trust PATH.
fn daemon_bin() -> String {
    let bin_name = if cfg!(windows) { "fluxpeer.exe" } else { "fluxpeer" };
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let sib = dir.join(bin_name);
        if sib.exists() {
            return sib.to_string_lossy().to_string();
        }
    }
    bin_name.to_string()
}

/// Start `fluxpeer up` with administrator rights (the TUN device needs root), then
/// hand the control token to the invoking user so this GUI can read it.
/// - macOS: native system auth dialog via `osascript` (without `nohup`, which fails
///   with `Inappropriate ioctl for device` when detached from a TTY).
/// - Windows: native UAC elevation via PowerShell `Start-Process -Verb RunAs`.
/// - Linux: native Polkit dialog via `pkexec` (falls back to manual `sudo` hint).
async fn start_daemon() -> Result<String, String> {
    #[cfg(target_os = "macos")]
    {
        let exe = daemon_bin();
        let user = std::env::var("USER").unwrap_or_default();
        // Detach stdin/stdout/stderr without `nohup` (macOS `nohup` fails with
        // "can't detach from console: Inappropriate ioctl for device" under osascript),
        // then wait up to 5s for /etc/fluxpeer/daemon.token and chown it to the user.
        let inner = format!(
            "mkdir -p /etc/fluxpeer && ('{exe}' up </dev/null >/tmp/fluxpeer-daemon.log 2>&1 &) && \
             for i in 1 2 3 4 5 6 7 8 9 10; do \
               if [ -f /etc/fluxpeer/daemon.token ]; then chown '{user}' /etc/fluxpeer/daemon.token && exit 0; fi; \
               sleep 0.5; \
             done; exit 1"
        );
        let script = format!(
            "do shell script \"{}\" with administrator privileges",
            inner.replace('\\', "\\\\").replace('"', "\\\"")
        );
        // osascript blocks on the system auth dialog → run it off the async executor.
        let out = tokio::task::spawn_blocking(move || std::process::Command::new("osascript").arg("-e").arg(&script).output())
            .await
            .map_err(|e| format!("join: {e}"))?
            .map_err(|e| format!("osascript: {e}"))?;
        if out.status.success() {
            Ok("daemon started".into())
        } else {
            let err = String::from_utf8_lossy(&out.stderr).to_string();
            if err.contains("-128") {
                Err("cancelled".into())
            } else {
                Err(format!("start failed: {}", err.trim()))
            }
        }
    }
    #[cfg(windows)]
    {
        let exe = daemon_bin();
        let ps = format!(
            "Start-Process -FilePath '{}' -ArgumentList 'up' -Verb RunAs -WindowStyle Hidden",
            exe.replace('\'', "''")
        );
        let out = tokio::task::spawn_blocking(move || {
            std::process::Command::new("powershell")
                .args(["-NoProfile", "-Command", &ps])
                .output()
        })
        .await
        .map_err(|e| format!("join: {e}"))?
        .map_err(|e| format!("powershell: {e}"))?;
        if out.status.success() {
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
            Ok("daemon started".into())
        } else {
            let err = String::from_utf8_lossy(&out.stderr).to_string();
            Err(format!("start failed (or UAC cancelled): {}", err.trim()))
        }
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        let exe = daemon_bin();
        let user = std::env::var("USER").unwrap_or_default();
        let sh = format!(
            "mkdir -p /etc/fluxpeer && ('{exe}' up </dev/null >/tmp/fluxpeer-daemon.log 2>&1 &) && \
             for i in 1 2 3 4 5 6 7 8 9 10; do \
               if [ -f /etc/fluxpeer/daemon.token ]; then chown '{user}' /etc/fluxpeer/daemon.token && exit 0; fi; \
               sleep 0.5; \
             done; exit 1"
        );
        let out = tokio::task::spawn_blocking(move || {
            std::process::Command::new("pkexec").args(["sh", "-c", &sh]).output()
        })
        .await
        .map_err(|e| format!("join: {e}"))?;
        match out {
            Ok(o) if o.status.success() => Ok("daemon started".into()),
            Ok(o) => {
                let err = String::from_utf8_lossy(&o.stderr).to_string();
                Err(format!("pkexec failed: {} (or run: sudo fluxpeer up)", err.trim()))
            }
            Err(_) => Err("Start the daemon manually: sudo fluxpeer up".into()),
        }
    }
}

fn theme_of(app: &App) -> Theme {
    iced_theme(app.dark)
}

/// Primary UI font with crisp Latin + CJK coverage; combined with
/// `Shaping::Advanced`, `cosmic-text` automatically falls back to native OS
/// fonts for Georgian (`SF Georgian`), Korean (`Apple SD Gothic Neo`), Arabic
/// (`Geeza Pro` with full RTL ligatures), etc.
fn ui_font() -> Font {
    #[cfg(target_os = "macos")]
    {
        Font::with_name("PingFang SC")
    }
    #[cfg(target_os = "windows")]
    {
        Font::with_name("Microsoft YaHei")
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        Font::with_name("Noto Sans CJK SC")
    }
}

fn bold() -> Font {
    Font { weight: iced::font::Weight::Semibold, ..ui_font() }
}

/// Font for a rendered DATA VALUE. Monospace is used for ASCII keys/IPs/numbers;
/// any non-ASCII localized value falls back to `ui_font()` for full script coverage.
fn vfont(s: &str) -> Font {
    if !s.is_ascii() {
        ui_font()
    } else {
        Font::MONOSPACE
    }
}

#[derive(Clone, Copy)]
enum ChipTone {
    Success,
    Warning,
    Danger,
    Neutral,
}

fn status_chip<'a>(label: String, tone: ChipTone) -> Element<'a, Message> {
    let p = pal();
    let (fg, style_fn): (Color, fn(&Theme) -> iced::widget::container::Style) = match tone {
        ChipTone::Success => (p.success, chip_success_style),
        ChipTone::Warning => (p.warning, chip_warning_style),
        ChipTone::Danger => (p.danger, chip_danger_style),
        ChipTone::Neutral => (p.text, chip_neutral_style),
    };
    container(text(label).size(12).color(fg))
        .padding([3, 8])
        .style(style_fn)
        .into()
}

// The canonical fluxpeer mark (bagua1-mesh: octagon mesh + hub) — the SAME asset
// the.app icon is built from (packaging/macos/make-app.sh), so the nav, tray and
// app icon never drift.
const LOGO: &[u8] = include_bytes!("../assets/mark.svg");

// The tray lives on the main thread (macOS NSStatusItem requirement); iced runs
// update() on that same thread, so a thread-local lets update() rebuild the menu.
thread_local! {
    static TRAY: std::cell::RefCell<Option<tray::Tray>> = const { std::cell::RefCell::new(None) };
}

/// Rebuild the tray menu when the networks or language change (cheap signature guard).
fn sync_tray(app: &mut App) {
    let sig = format!(
        "{:?}|{}",
        app.lang,
        app.nets.iter().map(|n| format!("{}:{}", n.iface, n.up)).collect::<Vec<_>>().join(",")
    );
    if sig == app.tray_sig {
        return;
    }
    app.tray_sig = sig;
    let nets: Vec<(String, bool)> = app.nets.iter().map(|n| (n.iface.clone(), n.up)).collect();
    let lang = app.lang;
    TRAY.with(|c| {
        if let Some(tr) = c.borrow_mut().as_mut() {
            tr.update_menu(&nets, lang);
        }
    });
}

/// Rasterize the bagua mark to an RGBA image handle (the iced `svg` widget renders
/// the thin strokes/tiny dots near-invisibly at nav size). Cached in `App`.
fn logo_handle(size: u32) -> Option<image::Handle> {
    Some(image::Handle::from_rgba(size, size, raster::render(LOGO, size)?))
}

fn main() -> iced::Result {
    // Tray (menu-bar / system-tray). Kept alive for the whole program; if it can't
    // be created on this platform we just run without it.
    TRAY.with(|c| *c.borrow_mut() = tray::build());
    iced::application("Fluxpeer", update, view)
        .theme(theme_of)
        .default_font(ui_font())
        .window(iced::window::Settings {
            size: iced::Size::new(960.0, 620.0),
            exit_on_close_request: false, // closing hides to the tray; Quit is in the tray menu
            ..Default::default()
        })
        .subscription(|_| {
            iced::Subscription::batch([
                iced::time::every(std::time::Duration::from_secs(2)).map(|_| Message::Tick),
                iced::time::every(std::time::Duration::from_millis(300)).map(|_| Message::TrayPoll),
                iced::window::close_requests().map(Message::HideWindow),
            ])
        })
        .run_with(boot)
}

#[derive(Clone, Debug, Default)]
struct Net {
    iface: String,
    control: String,
    up: bool,
    exit_node: bool,
    use_exit: String,
    kill_switch: bool,
    last_error: Option<String>,
    force_relay: bool,
    relay_anytls: bool,
    relay_bond: bool,
}
#[derive(Clone, Debug, Default)]
struct Iface {
    last_error: Option<String>,
    address: String,
    public_key: String,
    listen_port: u64,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct DaemonCapabilities {
    legacy_daemon: bool,
    schema_version: u32,
    relay_protocol_version: u32,
    tls_providers: Vec<String>,
    tls_hybrid_groups: Vec<String>,
    tls_hybrid_compiled: bool,
    peer_hybrid_carriers: Vec<String>,
    supports_security_floor: bool,
}

impl DaemonCapabilities {
    fn legacy() -> Self {
        Self {
            legacy_daemon: true,
            ..Default::default()
        }
    }
}

#[derive(Clone, Debug, Default)]
struct Peer {
    public_key: String,
    endpoint: String,
    allowed_ips: String,
    transport: String,
    last_handshake: u64,
    rx: u64,
    tx: u64,
    security_state: Option<String>,
    security_reason: Option<String>,
    relay_link_security: Option<String>,
}
#[derive(Clone, Debug, Default)]
struct Status {
    iface: Iface,
    peers: Vec<Peer>,
}
#[derive(Clone, Debug, Default)]
struct Snapshot {
    nets: Vec<Net>,
    status: Vec<(String, Status)>,
    status_error: Option<String>,
    capabilities: Option<DaemonCapabilities>,
}

struct App {
    addr: String,
    token: String,
    lang: Lang,
    nets: Vec<Net>,
    status: std::collections::HashMap<String, Status>,
    selected: Option<String>,
    join_input: String,
    msg: String,
    action_error: Option<String>,
    status_error: Option<String>,
    capabilities: Option<DaemonCapabilities>,
    prev: std::collections::HashMap<String, (u64, u64, std::time::Instant)>,
    rate: std::collections::HashMap<String, (f64, f64)>,
    s_mtu: String,
    s_dns: String,
    s_ep: String,
    s_exclude: String, // #3 split-exclude CIDRs (Settings input)
    editing: Option<String>, // iface whose raw config is open in the editor
    editor: text_editor::Content,
    importing: Option<ImportForm>, // a picked wg.conf awaiting control-server details
    tray_sig: String, // last tray-menu signature (nets + lang)
    logo: Option<image::Handle>,
    route: Route,                     // #6 which pane (Networks / Diagnostics)
    offline: bool,                    // #1 daemon unreachable (connection refused)
    starting: bool,                   // #1 a Start-daemon attempt is in flight
    confirm_leave: Option<String>,    // #2 iface awaiting a leave confirmation
    logs: String,                     // #6 tailed node log for the selected iface
    logs_iface: Option<String>,       // which iface app.logs belongs to
    launch_login: bool,               // #5 launch-at-login enabled (plist present)
    theme_mode: ThemeMode,            // System / Light / Dark preference
    dark: bool,                       // resolved dark flag for the active frame
    quit: quit::QuitState,
    adding: bool,                     // the "add a network" pane is open
    update_avail: Option<updater::UpdateInfo>,
}

/// A parsed WireGuard config waiting on the admin's control-server + network so its
/// peers can be batch-registered (the GUI form behind the Import button).
#[derive(Clone, Debug)]
struct ImportForm {
    net_name: String,           // default network name (the [Interface] comment / file)
    peers: usize,               // peer count, for the summary line
    devices: Vec<Value>,        // already-built import device list (sent verbatim)
    warnings: Vec<String>,      // non-fatal import warnings (e.g. stripped PresharedKey)
    server: String,             // control-server URL (input)
    password: String,           // admin password (input)
    network: String,            // target network id; blank = create a new one
}

#[derive(Debug, Clone)]
enum Message {
    Tick,
    TrayPoll,
    HideWindow(iced::window::Id),
    Loaded(Result<Snapshot, String>),
    Select(String),
    SetLang(Lang),
    SetThemeMode(ThemeMode),
    Toggle(String, bool),
    JoinInput(String),
    Join,
    OpenAdd,
    CancelAdd,
    Import,
    Imported(Option<String>),
    SMtu(String),
    SDns(String),
    SEp(String),
    SaveSettings,
    OpenEdit(String),
    ConfigLoaded(Result<String, String>),
    EditorAction(text_editor::Action),
    SaveConfig,
    CancelEdit,
    ImpServer(String),
    ImpPassword(String),
    ImpNetwork(String),
    ImpSubmit,
    ImpCancel,
    ImpDone(Result<String, String>),
    Acted(Result<String, String>),
    DismissActionError,
    QuitFinished(Result<(), String>),
    QuitAnyway,
    QuitCancel,
    // #2 leave
    Leave(String),
    LeaveConfirm(String),
    LeaveCancel,
    // #3 split-exclude + exit toggle
    SExclude(String),
    ToggleExit(bool),
    ToggleUseExit(bool),
    ToggleKillSwitch(bool),
    SetConnMode(ConnMode),
    // #6 diagnostics / logs
    GoTo(Route),
    LoadLogs,
    LogsLoaded(Result<(String, String), String>),
    // #5 launch at login
    ToggleLaunchLogin(bool),
    // #1 daemon lifecycle
    StartDaemon,
    DaemonStarted(Result<String, String>),
    // in-app update check
    UpdateChecked(Option<updater::UpdateInfo>),
    OpenUpdateUrl,
    DismissUpdate,
}

/// Initial UI language: explicit `FLUXPEER_LANG` override, else the system locale
/// (`LANG`/`LC_ALL` starting `zh` selects Chinese), else English.
fn startup_lang() -> Lang {
    if let Ok(v) = std::env::var("FLUXPEER_LANG")
        && let Some(l) = Lang::from_code(&v)
    {
        return l;
    }
    let loc = std::env::var("LANG").or_else(|_| std::env::var("LC_ALL")).unwrap_or_default();
    Lang::from_code(&loc).unwrap_or(Lang::En)
}

fn boot() -> (App, Task<Message>) {
    let addr = std::env::var("FLUXPEER_DAEMON_ADDR").unwrap_or_else(|_| DAEMON_ADDR.to_string());
    let token = resolve_token();
    let launch_login = login_at_login_enabled();
    let theme_mode = ThemeMode::from_env();
    let dark = theme_mode.is_dark();
    set_dark(dark);
    let app = App {
        addr: addr.clone(),
        token: token.clone(),
        lang: startup_lang(),
        nets: Vec::new(),
        status: std::collections::HashMap::new(),
        selected: None,
        join_input: String::new(),
        msg: String::new(),
        action_error: None,
        status_error: None,
        capabilities: None,
        prev: std::collections::HashMap::new(),
        rate: std::collections::HashMap::new(),
        s_mtu: String::new(),
        s_dns: String::new(),
        s_ep: String::new(),
        s_exclude: String::new(),
        editing: None,
        editor: text_editor::Content::new(),
        importing: None,
        tray_sig: String::new(),
        logo: logo_handle(96),
        route: if std::env::var("FLUXPEER_VIEW").is_ok_and(|v| v.starts_with("diag")) { Route::Diagnostics } else { Route::default() },
        offline: false,
        starting: false,
        confirm_leave: None,
        logs: String::new(),
        logs_iface: None,
        launch_login,
        theme_mode,
        dark,
        quit: quit::QuitState::default(),
        adding: std::env::var("FLUXPEER_VIEW").is_ok_and(|v| v.starts_with("add")),
        update_avail: None,
    };
    (
        app,
        Task::batch([
            Task::perform(load(addr, token), Message::Loaded),
            Task::perform(updater::check_for_update(), Message::UpdateChecked),
        ]),
    )
}

fn refresh(app: &App) -> Task<Message> {
    Task::perform(load(app.addr.clone(), app.token.clone()), Message::Loaded)
}

fn act(app: &App, body: Value) -> Task<Message> {
    Task::perform(daemon_action(app.addr.clone(), app.token.clone(), body), Message::Acted)
}

/// Reveal + focus the (possibly hidden) main window — used by the tray "Show" item.
fn show_window() -> Task<Message> {
    iced::window::get_latest().then(|maybe| match maybe {
        Some(id) => Task::batch([
            iced::window::change_mode(id, iced::window::Mode::Windowed),
            iced::window::gain_focus(id),
        ]),
        None => Task::none(),
    })
}

fn update(app: &mut App, message: Message) -> Task<Message> {
    match message {
        Message::Tick => {
            if app.theme_mode == ThemeMode::System {
                app.dark = ThemeMode::System.is_dark();
                set_dark(app.dark);
            }
            if app.editing.is_some() {
                Task::none()
            } else {
                refresh(app)
            }
        }
        Message::TrayPoll => {
            // Drain tray menu clicks (global receiver) and act.
            let mut out = Task::none();
            while let Ok(ev) = tray_icon::menu::MenuEvent::receiver().try_recv() {
                match ev.id.0.as_str() {
                    "quit" => {
                        if !app.quit.begin() { return Task::none(); }
                        return Task::perform(disconnect_for_quit(app.addr.clone(), app.token.clone()), Message::QuitFinished);
                    }
                    "connect_all" => {
                        let ts: Vec<_> = app.nets.iter().map(|n| act(app, json!({"cmd": "up", "iface": n.iface}))).collect();
                        out = Task::batch(ts);
                    }
                    "disconnect_all" => {
                        let ts: Vec<_> = app.nets.iter().map(|n| act(app, json!({"cmd": "down", "iface": n.iface}))).collect();
                        out = Task::batch(ts);
                    }
                    "show" => return show_window(),
                    id if id.starts_with("net:") => {
                        let iface = id.trim_start_matches("net:").to_string();
                        if let Some(n) = app.nets.iter().find(|x| x.iface == iface) {
                            let cmd = if n.up { "down" } else { "up" };
                            out = act(app, json!({"cmd": cmd, "iface": iface}));
                        }
                    }
                    _ => {}
                }
            }
            out
        }
        Message::HideWindow(id) => iced::window::change_mode(id, iced::window::Mode::Hidden),
        Message::Loaded(Ok(snap)) => {
            app.nets = snap.nets;
            app.status = snap.status.into_iter().collect();
            app.status_error = snap.status_error;
            if snap.capabilities.is_some() {
                app.capabilities = snap.capabilities;
            }
            if app.selected.is_none() || !app.nets.iter().any(|n| Some(&n.iface) == app.selected.as_ref()) {
                app.selected = app.nets.first().map(|n| n.iface.clone());
            }
            let now = std::time::Instant::now();
            for (iface, st) in &app.status {
                let rx: u64 = st.peers.iter().map(|p| p.rx).sum();
                let tx: u64 = st.peers.iter().map(|p| p.tx).sum();
                if let Some((prx, ptx, pt)) = app.prev.get(iface) {
                    let dt = now.duration_since(*pt).as_secs_f64();
                    if dt > 0.2 {
                        app.rate.insert(iface.clone(), ((rx.saturating_sub(*prx) as f64) / dt, (tx.saturating_sub(*ptx) as f64) / dt));
                    }
                }
                app.prev.insert(iface.clone(), (rx, tx, now));
            }
            app.msg.clear();
            app.offline = false;
            app.starting = false;
            sync_tray(app);
            if app.route == Route::Diagnostics && app.selected.is_some() {
                load_logs(app)
            } else {
                Task::none()
            }
        }
        Message::Loaded(Err(e)) => {
            app.offline = daemon_unreachable(&e);
            app.msg = e;
            Task::none()
        }
        Message::Select(iface) => {
            app.selected = Some(iface);
            app.route = Route::Networks;
            app.s_mtu.clear();
            app.s_dns.clear();
            app.s_ep.clear();
            app.s_exclude.clear();
            app.confirm_leave = None;
            app.logs.clear();
            app.logs_iface = None;
            if app.route == Route::Diagnostics {
                load_logs(app)
            } else {
                Task::none()
            }
        }
        Message::SetLang(lang) => {
            app.lang = lang;
            sync_tray(app);
            Task::none()
        }
        Message::SetThemeMode(mode) => {
            app.theme_mode = mode;
            app.dark = mode.is_dark();
            set_dark(app.dark);
            Task::none()
        }
        Message::Toggle(iface, up) => act(app, json!({"cmd": if up {"up"} else {"down"}, "iface": iface})),
        Message::JoinInput(s) => {
            app.join_input = s;
            Task::none()
        }
        Message::Join => {
            let tok = app.join_input.trim().to_string();
            if tok.is_empty() {
                app.msg = t(app.lang, "need_token");
                Task::none()
            } else {
                app.join_input.clear();
                app.adding = false;
                act(app, json!({"cmd": "join", "token": tok}))
            }
        }
        Message::OpenAdd => {
            app.adding = true;
            app.join_input.clear();
            app.msg.clear();
            Task::none()
        }
        Message::CancelAdd => {
            app.adding = false;
            app.join_input.clear();
            app.msg.clear();
            Task::none()
        }
        Message::Import => Task::perform(pick_file(), Message::Imported),
        Message::Imported(None) => Task::none(),
        Message::Imported(Some(content)) => {
            app.adding = false; // close the add pane; wg.conf opens its own form below
            let c = content.trim().to_string();
            if c.starts_with("fp://join/") {
                act(app, json!({"cmd": "join", "token": c}))
            } else if c.contains("[Interface]") {
                // A WireGuard config → open the control-side batch-import form.
                match fluxpeer_sdk::wgconf::parse(&c) {
                    Ok(conf) => {
                        let net_name = conf.interface.name.clone().unwrap_or_else(|| "imported".into());
                        match fluxpeer_sdk::build_import_devices(&conf, &net_name, false) {
                            Ok((devices, warnings)) => {
                                // Prefill the control-server from a network we already know.
                                let server = app.nets.iter().map(|n| n.control.clone()).find(|s| !s.is_empty()).unwrap_or_default();
                                app.msg.clear();
                                app.importing = Some(ImportForm {
                                    net_name,
                                    peers: conf.peers.len(),
                                    devices,
                                    warnings,
                                    server,
                                    password: String::new(),
                                    network: String::new(),
                                });
                                Task::none()
                            }
                            Err(e) => {
                                app.msg = format!("wg.conf: {e}");
                                Task::none()
                            }
                        }
                    }
                    Err(e) => {
                        app.msg = format!("wg.conf: {e}");
                        Task::none()
                    }
                }
            } else if let Ok(cfg) = serde_json::from_str::<Value>(&c) {
                act(app, json!({"cmd": "import", "config": cfg}))
            } else {
                app.msg = "unrecognized file (need a fp://join token, a WireGuard .conf, or a node config JSON)".into();
                Task::none()
            }
        }
        Message::ImpServer(s) => {
            if let Some(f) = app.importing.as_mut() {
                f.server = s;
            }
            Task::none()
        }
        Message::ImpPassword(s) => {
            if let Some(f) = app.importing.as_mut() {
                f.password = s;
            }
            Task::none()
        }
        Message::ImpNetwork(s) => {
            if let Some(f) = app.importing.as_mut() {
                f.network = s;
            }
            Task::none()
        }
        Message::ImpCancel => {
            app.importing = None;
            Task::none()
        }
        Message::ImpSubmit => match app.importing.as_ref() {
            Some(f) if f.server.trim().is_empty() => {
                app.msg = t(app.lang, "server_required");
                Task::none()
            }
            Some(f) => Task::perform(
                ctl_import(f.server.clone(), f.password.clone(), f.network.clone(), f.net_name.clone(), f.devices.clone()),
                Message::ImpDone,
            ),
            None => Task::none(),
        },
        Message::ImpDone(Ok(m)) => {
            app.importing = None;
            app.msg = m;
            refresh(app)
        }
        Message::ImpDone(Err(e)) => {
            // keep the form open so the admin can fix the server/password and retry
            app.msg = e;
            Task::none()
        }
        Message::SMtu(s) => {
            app.s_mtu = s;
            Task::none()
        }
        Message::SDns(s) => {
            app.s_dns = s;
            Task::none()
        }
        Message::SEp(s) => {
            app.s_ep = s;
            Task::none()
        }
        Message::SaveSettings => {
            let Some(iface) = app.selected.clone() else { return Task::none() };
            let mut body = json!({"cmd": "settings", "iface": iface});
            if let Ok(m) = app.s_mtu.trim().parse::<i64>() {
                body["mtu"] = json!(m);
            }
            if !app.s_dns.trim().is_empty() {
                let dns: Vec<&str> = app.s_dns.split(',').map(|x| x.trim()).filter(|x| !x.is_empty()).collect();
                body["dns"] = json!(dns);
            }
            if !app.s_ep.trim().is_empty() {
                body["endpoint"] = json!(app.s_ep.trim());
            }
            if !app.s_exclude.trim().is_empty() {
                let ex: Vec<&str> = app.s_exclude.split(',').map(|x| x.trim()).filter(|x| !x.is_empty()).collect();
                body["exclude_routes"] = json!(ex);
            }
            app.s_mtu.clear();
            app.s_dns.clear();
            app.s_ep.clear();
            app.s_exclude.clear();
            act(app, body)
        }
        Message::OpenEdit(iface) => {
            app.editing = Some(iface.clone());
            let (a, tk) = (app.addr.clone(), app.token.clone());
            Task::perform(
                async move {
                    let v = daemon_call(a, tk, json!({"cmd": "config", "iface": iface})).await?;
                    v.get("config")
                        .map(|c| serde_json::to_string_pretty(c).unwrap_or_default())
                        .ok_or_else(|| "no config".to_string())
                },
                Message::ConfigLoaded,
            )
        }
        Message::ConfigLoaded(Ok(text)) => {
            app.editor = text_editor::Content::with_text(&text);
            Task::none()
        }
        Message::ConfigLoaded(Err(e)) => {
            app.msg = e;
            app.editing = None;
            Task::none()
        }
        Message::EditorAction(a) => {
            app.editor.perform(a);
            Task::none()
        }
        Message::SaveConfig => {
            let Some(iface) = app.editing.clone() else { return Task::none() };
            match serde_json::from_str::<Value>(&app.editor.text()) {
                Ok(cfg) => {
                    app.editing = None;
                    act(app, json!({"cmd": "set-config", "iface": iface, "config": cfg}))
                }
                Err(e) => {
                    app.msg = format!("invalid JSON: {e}");
                    Task::none()
                }
            }
        }
        Message::CancelEdit => {
            app.editing = None;
            Task::none()
        }
        Message::QuitFinished(result) => {
            if app.quit.complete(result) { iced::exit() } else { show_window() }
        }
        Message::QuitAnyway => {
            if app.quit.can_force() { iced::exit() } else { Task::none() }
        }
        Message::QuitCancel => { app.quit = quit::QuitState::Idle; Task::none() }
        Message::Acted(Err(e)) => {
            app.action_error = Some(e);
            refresh(app)
        }
        Message::Acted(Ok(_)) => { app.action_error = None; refresh(app) },
        Message::DismissActionError => { app.action_error = None; Task::none() },
        Message::UpdateChecked(info) => {
            app.update_avail = info;
            Task::none()
        }
        Message::OpenUpdateUrl => {
            if let Some(info) = &app.update_avail {
                updater::open_url(&info.url);
            }
            Task::none()
        }
        Message::DismissUpdate => {
            app.update_avail = None;
            Task::none()
        }

        // #2 leave network (two-step confirm)
        Message::Leave(iface) => {
            app.confirm_leave = Some(iface);
            Task::none()
        }
        Message::LeaveCancel => {
            app.confirm_leave = None;
            Task::none()
        }
        Message::LeaveConfirm(iface) => {
            app.confirm_leave = None;
            if app.selected.as_deref() == Some(iface.as_str()) {
                app.selected = None;
            }
            act(app, json!({"cmd": "leave", "iface": iface}))
        }

        // #3 split-exclude input + exit-node toggle
        Message::SExclude(s) => {
            app.s_exclude = s;
            Task::none()
        }
        Message::ToggleUseExit(on) => {
            let Some(settings) = use_exit_settings(app.selected.as_deref(), on) else { return Task::none() };
            act(app, settings)
        }
        Message::ToggleKillSwitch(on) => {
            let Some(settings) = kill_switch_settings(app.selected.as_deref(), on) else { return Task::none() };
            act(app, settings)
        }
        Message::ToggleExit(on) => {
            let Some(iface) = app.selected.clone() else { return Task::none() };
            act(app, json!({"cmd": "settings", "iface": iface, "exit_node": on}))
        }
        Message::SetConnMode(m) => {
            let Some(iface) = app.selected.clone() else { return Task::none() };
            let (fr, at, bd) = m.flags();
            act(app, json!({"cmd": "settings", "iface": iface, "force_relay": fr, "relay_anytls": at, "relay_bond": bd}))
        }

        // #6 diagnostics / logs
        Message::GoTo(r) => {
            app.route = r;
            if r == Route::Diagnostics && app.selected.is_some() {
                load_logs(app)
            } else {
                Task::none()
            }
        }
        Message::LoadLogs => load_logs(app),
        Message::LogsLoaded(Ok((iface, log))) => {
            app.logs_iface = Some(iface);
            app.logs = log;
            Task::none()
        }
        Message::LogsLoaded(Err(e)) => {
            app.msg = e;
            Task::none()
        }

        // #5 launch at login
        Message::ToggleLaunchLogin(on) => {
            match set_launch_at_login(on) {
                Ok(()) => app.launch_login = on,
                Err(e) => app.msg = e,
            }
            Task::none()
        }

        // #1 daemon lifecycle: start it (admin rights) then re-read the token + retry
        Message::StartDaemon => {
            app.starting = true;
            app.msg.clear();
            Task::perform(start_daemon(), Message::DaemonStarted)
        }
        Message::DaemonStarted(Ok(_)) => {
            app.token = resolve_token();
            app.msg.clear();
            refresh(app)
        }
        Message::DaemonStarted(Err(e)) => {
            app.starting = false;
            app.msg = e;
            Task::none()
        }
    }
}

/// Kick off a tail of the selected network's node log.
fn load_logs(app: &App) -> Task<Message> {
    let Some(iface) = app.selected.clone() else { return Task::none() };
    let (a, tk) = (app.addr.clone(), app.token.clone());
    Task::perform(
        async move {
            let v = daemon_call(a, tk, json!({"cmd": "logs", "iface": iface, "lines": 300})).await?;
            if let Some(e) = v.get("error").and_then(|x| x.as_str()) {
                return Err(e.to_string());
            }
            Ok((iface, v["log"].as_str().unwrap_or("").to_string()))
        },
        Message::LogsLoaded,
    )
}

/// True when a load error means the daemon itself is unreachable (so the GUI shows
/// the Start-daemon card rather than a raw error) — refused connection or no token.
fn daemon_unreachable(e: &str) -> bool {
    let e = e.to_ascii_lowercase();
    e.contains("refused") || e.contains("no daemon token") || e.contains("connection reset") || e.contains("os error 61")
}

// ---- view ----

fn view(app: &App) -> Element<'_, Message> {
    set_dark(app.dark); // style closures run later this frame on this thread
    let p = pal();
    if let quit::QuitState::Failed(error) = &app.quit {
        let dialog = container(
            column![
                text(t(app.lang, "disconnect_failed")).size(20).font(bold()).color(p.text),
                text(error.clone()).size(14).color(p.secondary),
                row![
                    Space::with_width(Length::Fill),
                    button(text(t(app.lang, "cancel")).size(14))
                        .padding([8, 16])
                        .style(secondary_btn)
                        .on_press(Message::QuitCancel),
                    button(text(t(app.lang, "quit_anyway")).size(14))
                        .padding([8, 16])
                        .style(danger_btn)
                        .on_press(Message::QuitAnyway),
                ]
                .spacing(8),
            ]
            .spacing(16),
        )
        .padding(24)
        .max_width(520)
        .style(dialog_style);
        return container(dialog)
            .padding(24)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .into();
    }
    let content: Element<'_, Message> = if app.importing.is_some() {
        import_view(app)
    } else if app.adding {
        row![sidebar(app), add_view(app)].into()
    } else if app.editing.is_some() {
        editor_view(app)
    } else if app.route == Route::Diagnostics {
        row![sidebar(app), diagnostics_view(app)].into()
    } else {
        row![sidebar(app), detail(app)].into()
    };
    let mut root = column![];
    if let Some(info) = &app.update_avail {
        let banner = container(
            row![
                text(format!("{} {} ({})", t(app.lang, "update_avail"), info.tag, info.version))
                    .size(13)
                    .color(p.text)
                    .width(Length::Fill),
                button(text(t(app.lang, "update_download")).size(13))
                    .on_press(Message::OpenUpdateUrl)
                    .padding([6, 12])
                    .style(primary_btn),
                button(text(t(app.lang, "update_dismiss")).size(13))
                    .on_press(Message::DismissUpdate)
                    .padding([6, 10])
                    .style(ghost_btn),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
        )
        .padding([8, 16])
        .width(Length::Fill)
        .style(tip_bar_style);
        root = root.push(banner);
    }
    if let Some(error) = &app.action_error {
        let notice = container(
            row![
                text(error).size(13).color(p.text).width(Length::Fill),
                button(text(t(app.lang, "dismiss_error")).size(13))
                    .on_press(Message::DismissActionError)
                    .padding([6, 10])
                    .style(ghost_btn),
            ]
            .spacing(12)
            .align_y(iced::Alignment::Center),
        )
        .padding([10, 16])
        .width(Length::Fill)
        .style(warn_style);
        root = root.push(notice);
    }
    if let Some(error) = &app.status_error {
        let notice = container(
            text(format!("status unavailable: {error}")).size(13).color(p.text).width(Length::Fill),
        )
        .padding([10, 16])
        .width(Length::Fill)
        .style(warn_style);
        root = root.push(notice);
    }
    root.push(content).into()
}

/// A 1px horizontal rule that fills its slot (used in the "or" divider).
fn hr<'a>() -> Element<'a, Message> {
    container(Space::with_width(Length::Fill))
        .width(Length::Fill)
        .height(Length::Fixed(1.0))
        .style(|_t: &Theme| iced::widget::container::Style { background: Some(pal().line.into()), ..Default::default() })
        .into()
}

/// The "add a network" pane: two clearly-separated, carded paths — paste an invite
/// token (the common case) OR import a file (auto-detects fp://join link /
/// WireGuard.conf / node config JSON). Replaces the cramped sidebar token field.
fn add_view(app: &App) -> Element<'_, Message> {
    let p = pal();
    let header = row![
        text(t(app.lang, "add_title")).size(24).font(bold()).color(p.text),
        Space::with_width(Length::Fill),
        button(text(t(app.lang, "cancel")).size(14)).style(ghost_btn).padding([6, 12]).on_press(Message::CancelAdd),
    ]
    .align_y(iced::Alignment::Center);

    // path 1 — invite token (primary).
    let token_card = container(
        column![
            text(t(app.lang, "method_token")).size(15).font(bold()).color(p.text),
            text(t(app.lang, "token_desc")).size(13).color(p.secondary),
            text_input(&t(app.lang, "paste_token"), &app.join_input)
                .on_input(Message::JoinInput)
                .on_submit(Message::Join)
                .size(14)
                .padding([9, 12])
                .style(input_style),
            row![
                Space::with_width(Length::Fill),
                button(text(t(app.lang, "add_network")).size(14))
                    .style(primary_btn)
                    .padding([8, 18])
                    .on_press(Message::Join),
            ],
        ]
        .spacing(12),
    )
    .padding(20)
    .width(Length::Fill)
    .style(card_style);

    let divider = row![hr(), text(t(app.lang, "or_sep")).size(12).color(p.secondary), hr()]
        .spacing(12)
        .align_y(iced::Alignment::Center);

    // path 2 — import a file.
    let file_card = container(
        column![
            text(t(app.lang, "method_file")).size(15).font(bold()).color(p.text),
            text(t(app.lang, "file_supports")).size(13).color(p.secondary),
            row![
                button(text(t(app.lang, "choose_file")).size(14))
                    .style(secondary_btn)
                    .padding([8, 18])
                    .on_press(Message::Import),
                Space::with_width(Length::Fill),
            ],
        ]
        .spacing(12),
    )
    .padding(20)
    .width(Length::Fill)
    .style(card_style);

    let mut col = column![header, text(t(app.lang, "add_intro")).size(14).color(p.secondary), token_card, divider, file_card]
        .spacing(16)
        .max_width(520);
    if !app.msg.is_empty() {
        col = col.push(
            container(text(app.msg.clone()).size(13).color(p.danger))
                .padding([10, 12])
                .width(Length::Fill)
                .style(danger_notice_style),
        );
    }
    container(col).padding(32).center_x(Length::Fill).into()
}

/// The control-side wg.conf import form: shown after the user picks a WireGuard
/// `.conf` via the Import button. Collects the control-server + admin password +
/// target network, then batch-registers the parsed peers as devices.
fn import_view(app: &App) -> Element<'_, Message> {
    let Some(f) = app.importing.as_ref() else {
        return row![sidebar(app), detail(app)].into();
    };
    let p = pal();
    let summary = format!("{} · 1 {} + {} {}", f.net_name, t(app.lang, "interface"), f.peers, t(app.lang, "peers_count"));
    let s_server = t(app.lang, "ctl_server_url");
    let s_pw = t(app.lang, "admin_password");
    let s_net = t(app.lang, "target_network");
    let mut col = column![
        text(t(app.lang, "import_wg_title")).size(20).font(bold()).color(p.text),
        text(summary).size(13).color(p.secondary),
    ]
    .spacing(14)
    .max_width(560);
    if !f.warnings.is_empty() {
        let mut warn_col = column![].spacing(4);
        for w in &f.warnings {
            warn_col = warn_col.push(text(w.clone()).size(12).color(p.text));
        }
        col = col.push(
            container(warn_col)
                .padding([10, 12])
                .width(Length::Fill)
                .style(warn_style),
        );
    }
    col = col
        .push(text_input(&s_server, &f.server).on_input(Message::ImpServer).size(14).padding([9, 12]).style(input_style))
        .push(text_input(&s_pw, &f.password).on_input(Message::ImpPassword).secure(true).size(14).padding([9, 12]).style(input_style))
        .push(text_input(&s_net, &f.network).on_input(Message::ImpNetwork).size(14).padding([9, 12]).style(input_style))
        .push(
            row![
                button(text(t(app.lang, "do_import")).size(14)).style(primary_btn).padding([8, 16]).on_press(Message::ImpSubmit),
                button(text(t(app.lang, "cancel")).size(14)).style(secondary_btn).padding([8, 16]).on_press(Message::ImpCancel),
            ]
            .spacing(8),
        );
    if !app.msg.is_empty() {
        col = col.push(text(app.msg.clone()).size(13).color(p.secondary));
    }
    container(col).padding(32).center_x(Length::Fill).into()
}

fn editor_view(app: &App) -> Element<'_, Message> {
    let p = pal();
    let title = format!("{} · {}", t(app.lang, "edit"), app.editing.clone().unwrap_or_default());
    container(
        column![
            text(title).size(20).font(bold()).color(p.text),
            text_editor(&app.editor)
                .on_action(Message::EditorAction)
                .height(Length::Fill)
                .font(Font::MONOSPACE)
                .size(13)
                .padding(12)
                .style(editor_style),
            row![
                button(text(t(app.lang, "save")).size(14)).style(primary_btn).padding([8, 16]).on_press(Message::SaveConfig),
                button(text(t(app.lang, "cancel")).size(14)).style(secondary_btn).padding([8, 16]).on_press(Message::CancelEdit),
            ]
            .spacing(8),
        ]
        .spacing(16),
    )
    .padding(32)
    .into()
}

fn sidebar(app: &App) -> Element<'_, Message> {
    let p = pal();
    let mut head = row![];
    if let Some(logo) = &app.logo { head = head.push(image(logo.clone()).width(28).height(28)); }
    let head = head
        .push(text("Fluxpeer").size(17).font(bold()).color(p.text))
        .push(Space::with_width(Length::Fill))
        .push(
            pick_list(&Lang::ALL[..], Some(app.lang), Message::SetLang)
                .text_shaping(Shaping::Advanced)
                .text_size(12)
                .padding([5, 8])
                .width(Length::Fixed(98.0))
                .style(pick_list_style)
                .menu_style(pick_list_menu_style),
        )
        .spacing(8)
        .align_y(iced::Alignment::Center);

    let mut list = column![].spacing(4);
    for n in &app.nets {
        let selected = Some(&n.iface) == app.selected.as_ref() && app.route == Route::Networks && !app.adding;
        let dot = text(if n.up { "●" } else { "○" }).size(10).color(if n.up { p.success } else { p.control });
        let label = if selected {
            text(n.iface.clone()).size(14).font(bold()).color(p.primary)
        } else {
            text(n.iface.clone()).size(14).color(p.text)
        };
        let btn = button(row![dot, label].spacing(10).align_y(iced::Alignment::Center))
            .width(Length::Fill)
            .padding([9, 12])
            .on_press(Message::Select(n.iface.clone()))
            .style(if selected { row_selected } else { row_plain });
        list = list.push(btn);
    }
    if app.nets.is_empty() {
        list = list.push(
            container(text(t(app.lang, "no_networks")).size(13).color(p.secondary))
                .padding([8, 4]),
        );
    }

    // One clear entry — the token field + import paths live in the add pane now.
    let add = button(text(format!("＋  {}", t(app.lang, "add_network"))).size(14))
        .width(Length::Fill)
        .padding([9, 12])
        .style(primary_btn)
        .on_press(Message::OpenAdd);

    // Footer collapses to ONE row: a live daemon-status pill that doubles as the
    // entry to Diagnostics (so the bottom isn't a wall of buttons). Launch-at-login
    // moved into the Diagnostics pane. Selecting a network returns to the detail.
    let (ddot, dlabel, dcolor) = if app.offline {
        ("○", t(app.lang, "daemon_offline"), p.danger)
    } else {
        ("●", t(app.lang, "daemon_running"), p.success)
    };
    let status = button(
        row![
            text(ddot).size(10).color(dcolor),
            text(dlabel).size(12).color(p.secondary),
            Space::with_width(Length::Fill),
            text(format!("{} ›", t(app.lang, "diagnostics"))).size(12).color(p.secondary),
        ]
        .spacing(7)
        .align_y(iced::Alignment::Center),
    )
    .width(Length::Fill)
    .padding([8, 10])
    .style(if app.route == Route::Diagnostics && !app.adding { row_selected } else { row_plain })
    .on_press(Message::GoTo(Route::Diagnostics));

    container(column![head, hr(), vscroll(list), add, status].spacing(14).padding([18, 14]))
        .width(Length::Fixed(SIDEBAR_WIDTH))
        .height(Length::Fill)
        .style(sidebar_style)
        .into()
}

/// A vertical scrollable whose scrollbar has a margin, so it doesn't butt up against
/// the content or the window edge (the default scrollbar is flush — looks cramped).
/// Used for every scroll area so they're consistent.
fn vscroll<'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    scrollable(content)
        .direction(iced::widget::scrollable::Direction::Vertical(
            iced::widget::scrollable::Scrollbar::new().width(6).scroller_width(6).margin(6),
        ))
        .height(Length::Fill)
        .into()
}

fn detail(app: &App) -> Element<'_, Message> {
    if app.offline {
        return offline_card(app);
    }
    let p = pal();
    let Some(iface) = app.selected.as_ref() else {
        let m = if app.msg.is_empty() { t(app.lang, "select_network") } else { app.msg.clone() };
        return container(
            column![
                text(t(app.lang, "networks_nav")).size(17).font(bold()).color(p.text),
                text(m).size(13).color(p.secondary),
            ]
            .spacing(8)
            .max_width(360)
            .align_x(iced::Alignment::Center),
        )
        .padding([48, 32])
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into();
    };
    let net = app.nets.iter().find(|n| &n.iface == iface).cloned().unwrap_or_default();
    let st = app.status.get(iface);

    let toggle = if net.up {
        button(text(t(app.lang, "deactivate")).size(14))
            .style(secondary_btn)
            .padding([7, 14])
            .on_press(Message::Toggle(net.iface.clone(), false))
    } else {
        button(text(t(app.lang, "activate")).size(14))
            .style(primary_btn)
            .padding([7, 16])
            .on_press(Message::Toggle(net.iface.clone(), true))
    };
    let state_chip = if net.up {
        status_chip(format!("● {}", t(app.lang, "active")), ChipTone::Success)
    } else {
        status_chip(format!("○ {}", t(app.lang, "inactive")), ChipTone::Neutral)
    };
    let header = row![
        row![
            text(net.iface.clone()).size(24).font(bold()).color(p.text),
            state_chip,
        ]
        .spacing(10)
        .align_y(iced::Alignment::Center),
        Space::with_width(Length::Fill),
        button(text(t(app.lang, "leave")).size(14)).style(danger_quiet_btn).padding([7, 12]).on_press(Message::Leave(net.iface.clone())),
        button(text(t(app.lang, "edit")).size(14)).style(ghost_btn).padding([7, 12]).on_press(Message::OpenEdit(net.iface.clone())),
        toggle,
    ]
    .spacing(8)
    .align_y(iced::Alignment::Center);

    let mut body = column![header, hr()].spacing(16);

    // #2 leave confirmation strip
    if app.confirm_leave.as_deref() == Some(net.iface.as_str()) {
        body = body.push(
            container(
                column![
                    text(t(app.lang, "leave_q")).size(13).color(p.text),
                    row![
                        button(text(t(app.lang, "confirm_leave")).size(13))
                            .style(danger_btn)
                            .padding([7, 14])
                            .on_press(Message::LeaveConfirm(net.iface.clone())),
                        button(text(t(app.lang, "cancel")).size(13))
                            .style(secondary_btn)
                            .padding([7, 14])
                            .on_press(Message::LeaveCancel),
                    ]
                    .spacing(8),
                ]
                .spacing(12),
            )
            .padding(14)
            .width(Length::Fill)
            .style(warn_style),
        );
    }

    if net.up {
        let total_rx: u64 = st.map(|s| s.peers.iter().map(|p| p.rx).sum()).unwrap_or(0);
        let total_tx: u64 = st.map(|s| s.peers.iter().map(|p| p.tx).sum()).unwrap_or(0);
        let (rrx, rtx) = app.rate.get(iface).copied().unwrap_or((0.0, 0.0));
        body = body.push(section(t(app.lang, "traffic"), vec![
            (t(app.lang, "total"), format!("↓ {}   ↑ {}", human(total_rx), human(total_tx))),
            (t(app.lang, "now"), format!("↓ {}/s   ↑ {}/s", human(rrx as u64), human(rtx as u64))),
        ]));
    }

    // #3 tunnel mode: full-tunnel iff some peer routes 0.0.0.0/0 to us.
    let full_tunnel = st.map(|s| s.peers.iter().any(|p| p.allowed_ips.split(',').any(|c| c.trim() == "0.0.0.0/0" || c.trim() == "::/0"))).unwrap_or(false);

    let mut irows = vec![(t(app.lang, "control_server"), net.control.clone())];
    if let Some(s) = st {
        if !s.iface.public_key.is_empty() {
            irows.push((t(app.lang, "public_key"), s.iface.public_key.clone()));
        }
        if !s.iface.address.is_empty() {
            irows.push((t(app.lang, "addresses"), s.iface.address.clone()));
        }
        if s.iface.listen_port != 0 {
            irows.push((t(app.lang, "listen_port"), s.iface.listen_port.to_string()));
        }
    }
    body = body.push(section(t(app.lang, "interface"), irows));

    if let Some(error) = st.and_then(|s| s.iface.last_error.as_ref()).or(net.last_error.as_ref()) {
        let mut err_col = column![text(error.clone()).size(13).color(p.danger)].spacing(4);
        if error.contains("kill_switch_dns_blocked:") {
            err_col = err_col.push(text(t(app.lang, "kill_switch_dns_blocked_hint")).size(13).color(p.text));
        }
        body = body.push(
            container(err_col)
                .padding(12)
                .width(Length::Fill)
                .style(danger_notice_style),
        );
    }

    // Exit / routing card — kept next to the interface info, above the peer list.
    body = body.push(exit_card(app, &net, full_tunnel));

    if let Some(s) = st {
        for peer in &s.peers {
            body = body.push(peer_card(app, peer));
        }
    } else if net.up {
        body = body.push(status_chip(t(app.lang, "connecting"), ChipTone::Warning));
    }

    let srow = |label: String, ph: &'static str, val: &str, on: fn(String) -> Message| {
        row![
            text(label).size(13).color(p.secondary).width(Length::Fixed(140.0)),
            text_input(ph, val).on_input(on).size(14).padding([7, 10]).style(input_style),
        ]
        .spacing(12)
        .align_y(iced::Alignment::Center)
    };
    // Connection mode — a friendly selector over the transport-policy flags. Applies
    // on selection (restarts the network), like the exit toggle.
    let cur_mode = ConnMode::from_net(&net);
    let mode_items: Vec<ModeItem> = ConnMode::ALL.iter().map(|&m| ModeItem { mode: m, label: t(app.lang, m.key()) }).collect();
    let mode_row = row![
        text(t(app.lang, "conn_mode")).size(13).color(p.secondary).width(Length::Fixed(140.0)),
        pick_list(mode_items, Some(ModeItem { mode: cur_mode, label: t(app.lang, cur_mode.key()) }), |it| Message::SetConnMode(it.mode))
            .text_shaping(Shaping::Advanced)
            .text_size(14)
            .padding([7, 10])
            .style(pick_list_style)
            .menu_style(pick_list_menu_style),
    ]
    .spacing(12)
    .align_y(iced::Alignment::Center);

    body = body.push(
        container(
            column![
                text(t(app.lang, "settings").to_uppercase()).size(11).color(p.secondary).font(bold()),
                mode_row,
                text(t(app.lang, "conn_mode_hint")).size(12).color(p.secondary),
                srow(t(app.lang, "mtu"), "e.g. 1380", &app.s_mtu, Message::SMtu),
                srow(t(app.lang, "dns"), "1.1.1.1, 8.8.8.8", &app.s_dns, Message::SDns),
                srow(t(app.lang, "endpoint"), "203.0.113.5:51820", &app.s_ep, Message::SEp),
                srow(t(app.lang, "exclude_routes"), "10.0.0.0/8, 192.168.0.0/16", &app.s_exclude, Message::SExclude),
                text(t(app.lang, "split_hint")).size(12).color(p.secondary),
                row![
                    button(text(t(app.lang, "save")).size(14)).style(primary_btn).padding([8, 16]).on_press(Message::SaveSettings),
                ],
            ]
            .spacing(12),
        )
        .padding(18)
        .width(Length::Fill)
        .style(card_style),
    );

    container(vscroll(body)).padding([24, 32]).width(Length::Fill).into()
}

/// The "exit node" card: explains + controls the two distinct exit concepts so the
/// "act as exit node" toggle stops being cryptic. fluxpeer is split-tunnel by
/// default (you choose what is routed via AllowedIPs); it never routes 0.0.0.0/0
/// by default and is not a public-exit VPN.
fn exit_card<'a>(app: &App, net: &Net, full_tunnel: bool) -> Element<'a, Message> {
    let p = pal();
    let mode = t(app.lang, if full_tunnel { "full_tunnel" } else { "split_tunnel" });
    let mut col = column![
        text(t(app.lang, "exit_card_title").to_uppercase()).size(11).color(p.secondary).font(bold()),
        // The live mode is separate from the explicit consumer preference.
        row![
            text(t(app.lang, "outbound_mode")).size(13).color(p.secondary).width(Length::Fixed(140.0)),
            text(mode).size(14).color(p.text),
        ]
        .spacing(12)
        .align_y(iced::Alignment::Center),
    ]
    .spacing(10);

    col = col.push(
        checkbox(t(app.lang, "use_exit"), !matches!(net.use_exit.as_str(), "" | "off"))
            .on_toggle(Message::ToggleUseExit)
            .text_shaping(Shaping::Advanced)
            .size(18)
            .text_size(14)
            .style(check_style),
    );
    col = col.push(text(t(app.lang, "use_exit_desc")).size(12).color(p.secondary));
    col = col.push(
        checkbox(t(app.lang, "kill_switch"), net.kill_switch)
            .on_toggle(Message::ToggleKillSwitch)
            .text_shaping(Shaping::Advanced)
            .size(18)
            .text_size(14)
            .style(check_style),
    );
    col = col.push(text(t(app.lang, "kill_switch_desc")).size(12).color(p.secondary));

    // (2) the opt-in "be an exit for others" role — clearly scoped + explained.
    // Supported on Linux (iptables), Windows (WinNAT) and macOS (pf).
    col = col.push(
        checkbox(t(app.lang, "be_exit"), net.exit_node)
            .on_toggle(Message::ToggleExit)
            .text_shaping(Shaping::Advanced)
            .size(18)
            .text_size(14)
            .style(check_style),
    );
    col = col.push(text(t(app.lang, "be_exit_desc")).size(12).color(p.secondary));
    container(col).padding(18).width(Length::Fill).style(card_style).into()
}

/// One peer's card with a live online/offline RF status chip (#4): a peer is "online"
/// when its last handshake was within 180s (WireGuard's keepalive window).
fn peer_card<'a>(app: &App, peer: &Peer) -> Element<'a, Message> {
    let p = pal();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let online = peer.last_handshake != 0 && now.saturating_sub(peer.last_handshake) < 180;
    let status = if online {
        status_chip(format!("● {}", t(app.lang, "online")), ChipTone::Success)
    } else {
        status_chip(format!("○ {}", t(app.lang, "offline")), ChipTone::Neutral)
    };
    let mut head = row![
        text(t(app.lang, "peer").to_uppercase()).size(11).color(p.secondary).font(bold()),
        Space::with_width(Length::Fill),
    ]
    .spacing(8)
    .align_y(iced::Alignment::Center);
    if !peer.transport.is_empty() {
        let tone = if peer.transport.to_ascii_lowercase().contains("relay") {
            ChipTone::Warning
        } else {
            ChipTone::Neutral
        };
        head = head.push(status_chip(peer.transport.clone(), tone));
    }
    if let Some(sec_state) = &peer.security_state {
        let tone = match sec_state.as_str() {
            "blocked" => ChipTone::Warning,
            "hybrid-active" => ChipTone::Success,
            _ => ChipTone::Neutral,
        };
        head = head.push(status_chip(format!("peer:{sec_state}"), tone));
    }
    if let Some(relay_sec) = &peer.relay_link_security {
        head = head.push(status_chip(format!("relay:{relay_sec}"), ChipTone::Neutral));
    }
    head = head.push(status);

    let mut rows = vec![
        (t(app.lang, "public_key"), short(&peer.public_key)),
        (t(app.lang, "endpoint"), if peer.endpoint.is_empty() { "—".into() } else { peer.endpoint.clone() }),
        (t(app.lang, "allowed_ips"), if peer.allowed_ips.is_empty() { "—".into() } else { peer.allowed_ips.clone() }),
        (t(app.lang, "latest_handshake"), ago(peer.last_handshake, app.lang)),
        (t(app.lang, "transfer"), format!("↓ {}  ↑ {}", human(peer.rx), human(peer.tx))),
    ];
    if let Some(reason) = &peer.security_reason
        && !reason.is_empty()
    {
        rows.push(("Security Reason".into(), reason.clone()));
    }
    let mut col = column![head].spacing(10);
    for (k, v) in rows {
        let f = vfont(&v);
        col = col.push(
            row![
                text(k).size(13).color(p.secondary).width(Length::Fixed(140.0)),
                text(v).size(14).font(f).color(p.text),
            ]
            .spacing(12)
            .align_y(iced::Alignment::Center),
        );
    }
    container(col).padding(18).width(Length::Fill).style(card_style).into()
}

/// #1 — the daemon isn't reachable: a centered card explaining why + a Start button
/// (admin auth) so a fresh install can connect without dropping to a terminal.
fn offline_card(app: &App) -> Element<'_, Message> {
    let p = pal();
    let mut btn = button(text(if app.starting { t(app.lang, "starting") } else { t(app.lang, "start_daemon") }).size(14))
        .style(primary_btn)
        .padding([9, 18]);
    if !app.starting {
        btn = btn.on_press(Message::StartDaemon);
    }
    let mut col = column![
        text(t(app.lang, "daemon_offline_title")).size(20).font(bold()).color(p.text),
        text(t(app.lang, "daemon_offline_body")).size(14).color(p.secondary),
        btn,
        text(format!("{}: sudo fluxpeer up", t(app.lang, "daemon"))).size(12).font(ui_font()).color(p.control),
    ]
    .spacing(14)
    .max_width(420);
    if !app.msg.is_empty() && app.msg != "cancelled" {
        col = col.push(
            container(text(app.msg.clone()).size(13).color(p.danger))
                .padding([10, 12])
                .width(Length::Fill)
                .style(danger_notice_style),
        );
    }
    container(col).padding([48, 32]).center_x(Length::Fill).center_y(Length::Fill).into()
}

/// #6 — diagnostics pane: daemon reachability + the selected network's node log tail.
fn diagnostics_view(app: &App) -> Element<'_, Message> {
    let p = pal();
    let daemon_chip = if app.offline {
        status_chip(format!("○ {}", t(app.lang, "unreachable")), ChipTone::Danger)
    } else {
        status_chip(format!("● {}", t(app.lang, "reachable")), ChipTone::Success)
    };
    let head = row![
        button(text(format!("‹ {}", t(app.lang, "networks_nav"))).size(13))
            .style(ghost_btn)
            .padding([6, 10])
            .on_press(Message::GoTo(Route::Networks)),
        text(t(app.lang, "diagnostics")).size(24).font(bold()).color(p.text),
        daemon_chip,
        Space::with_width(Length::Fill),
        button(text(t(app.lang, "refresh_logs")).size(13))
            .style(quiet_btn)
            .padding([7, 14])
            .on_press(Message::LoadLogs),
    ]
    .spacing(10)
    .align_y(iced::Alignment::Center);

    let up_n = app.nets.iter().filter(|n| n.up).count();
    let info = section(t(app.lang, "daemon"), vec![
        (t(app.lang, "daemon_address"), app.addr.clone()),
        (t(app.lang, "status"), if app.offline { t(app.lang, "unreachable") } else { t(app.lang, "reachable") }),
        (t(app.lang, "daemon_token"), if app.token.is_empty() { "—".into() } else { format!("{}…", &app.token[..app.token.len().min(8)]) }),
        (t(app.lang, "networks_nav"), format!("{} ({} {})", app.nets.len(), up_n, t(app.lang, "up_count"))),
    ]);

    // 3-mode RF segmented control: System / Light / Dark.
    let mut seg_row = row![].spacing(2);
    for mode in ThemeMode::ALL {
        let active = app.theme_mode == mode;
        let lbl = if active {
            text(t(app.lang, mode.key())).size(13).font(bold())
        } else {
            text(t(app.lang, mode.key())).size(13)
        };
        seg_row = seg_row.push(
            button(lbl)
                .padding([5, 12])
                .style(if active { segment_active_btn } else { segment_inactive_btn })
                .on_press(Message::SetThemeMode(mode)),
        );
    }
    let theme_picker = row![
        text(t(app.lang, "theme")).size(13).color(p.secondary).width(Length::Fixed(140.0)),
        container(seg_row).padding(2).style(segmented_track_style),
    ]
    .spacing(12)
    .align_y(iced::Alignment::Center);

    // Preferences (moved out of the sidebar to declutter it).
    let prefs = container(
        column![
            text(t(app.lang, "preferences").to_uppercase()).size(11).color(p.secondary).font(bold()),
            theme_picker,
            checkbox(t(app.lang, "launch_at_login"), app.launch_login)
                .on_toggle(Message::ToggleLaunchLogin)
                .text_shaping(Shaping::Advanced)
                .size(18)
                .text_size(14)
                .style(check_style),
        ]
        .spacing(12),
    )
    .padding(18)
    .width(Length::Fill)
    .style(card_style);

    let log_title = match &app.logs_iface {
        Some(i) => format!("{} · {}", t(app.lang, "diagnostics"), i),
        None => t(app.lang, "select_for_logs"),
    };
    let log_body: Element<'_, Message> = if app.selected.is_none() {
        text(t(app.lang, "select_for_logs")).size(13).color(p.secondary).into()
    } else if app.logs.trim().is_empty() {
        text(t(app.lang, "no_logs")).size(13).color(p.secondary).into()
    } else {
        vscroll(text(app.logs.clone()).size(12).font(Font::MONOSPACE).color(p.text))
    };
    let log_card = container(
        column![
            text(log_title).size(13).color(p.secondary).font(bold()),
            log_body,
        ]
        .spacing(10),
    )
    .padding(18)
    .width(Length::Fill)
    .height(Length::Fill)
    .style(card_style);

    container(column![head, hr(), info, prefs, log_card].spacing(16))
        .padding([24, 32])
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn section(title: String, rows: Vec<(String, String)>) -> Element<'static, Message> {
    let p = pal();
    let mut col = column![text(title.to_uppercase()).size(11).color(p.secondary).font(bold())].spacing(10);
    for (k, v) in rows {
        let f = vfont(&v);
        col = col.push(
            row![
                text(k).size(13).color(p.secondary).width(Length::Fixed(140.0)),
                text(v).size(14).font(f).color(p.text),
            ]
            .spacing(12)
            .align_y(iced::Alignment::Center),
        );
    }
    container(col).padding(18).width(Length::Fill).style(card_style).into()
}

fn short(key: &str) -> String {
    if key.len() > 20 {
        format!("{}…{}", &key[..10], &key[key.len() - 6..])
    } else {
        key.to_string()
    }
}

fn human(n: u64) -> String {
    let u = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut f = n as f64;
    let mut i = 0;
    while f >= 1024.0 && i < u.len() - 1 {
        f /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{n} B")
    } else {
        format!("{f:.2} {}", u[i])
    }
}

fn ago(unix: u64, lang: Lang) -> String {
    if unix == 0 {
        return t(lang, "never").to_string();
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let d = now.saturating_sub(unix);
    let (en, zh) = if d < 60 {
        (format!("{d} seconds ago"), format!("{d} 秒前"))
    } else if d < 3600 {
        (format!("{} minutes ago", d / 60), format!("{} 分钟前", d / 60))
    } else {
        (format!("{} hours ago", d / 3600), format!("{} 小时前", d / 3600))
    };
    match lang {
        Lang::Zh => zh,
        _ => en,
    }
}

// ---- daemon client + file import ----

async fn pick_file() -> Option<String> {
    let fh = rfd::AsyncFileDialog::new()
        .add_filter("fluxpeer config / token", &["json", "conf", "txt"])
        .pick_file()
        .await?;
    Some(String::from_utf8_lossy(&fh.read().await).to_string())
}

/// Batch-register a parsed wg.conf's devices at the control-server (admin import).
/// A blank `network` creates a new one named after the `[Interface]`.
async fn ctl_import(server: String, password: String, network: String, net_name: String, devices: Vec<Value>) -> Result<String, String> {
    let client = fluxpeer_sdk::Client::with_password(server.trim(), password.trim());
    let net_id = if network.trim().is_empty() {
        let net = client.create_network(net_name.trim()).await.map_err(|e| format!("create network: {e}"))?;
        net["id"].as_str().ok_or_else(|| "create network: missing id".to_string())?.to_string()
    } else {
        network.trim().to_string()
    };
    let res = client
        .import_devices(&net_id, &Value::Array(devices))
        .await
        .map_err(|e| format!("import: {e}"))?;
    let created = res["created"].as_array().map(|a| a.len()).unwrap_or(0);
    let skipped = res["skipped"].as_array().map(|a| a.len()).unwrap_or(0);
    Ok(format!("✓ {created} devices → {net_id}{}", if skipped > 0 { format!(", {skipped} skipped") } else { String::new() }))
}

async fn daemon_call(addr: String, token: String, mut body: Value) -> Result<Value, String> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    body["auth"] = json!(token);
    let mut stream = tokio::net::TcpStream::connect(&addr).await.map_err(|e| format!("connect {addr}: {e}"))?;
    stream.write_all((body.to_string() + "\n").as_bytes()).await.map_err(|e| e.to_string())?;
    let mut buf = Vec::new();
    stream.read_to_end(&mut buf).await.map_err(|e| e.to_string())?;
    serde_json::from_slice(&buf).map_err(|e| format!("decode: {e}"))
}

async fn disconnect_for_quit(addr: String, token: String) -> Result<(), String> {
    let value = tokio::time::timeout(std::time::Duration::from_secs(30),
        daemon_call(addr, token, json!({"cmd":"shutdown"}))).await
        .map_err(|_| "daemon disconnection timed out".to_string())??;
    quit::check_ack(value)
}

async fn daemon_action(addr: String, token: String, body: Value) -> Result<String, String> {
    let v = daemon_call(addr, token, body).await?;
    match v.get("error").and_then(|x| x.as_str()) {
        Some(e) => Err(e.to_string()),
        None => Ok(v.to_string()),
    }
}

fn parse_capabilities_response(resp: Result<Value, String>) -> Option<DaemonCapabilities> {
    let v = resp.ok()?;
    if let Some(err) = v.get("error").and_then(|x| x.as_str()) {
        if err.contains("unknown cmd") {
            return Some(DaemonCapabilities::legacy());
        }
        return None;
    }
    let str_list = |key: &str| {
        v.get(key)
            .and_then(|a| a.as_array())
            .map(|items| {
                items
                    .iter()
                    .filter_map(|x| x.as_str().map(String::from))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    };
    Some(DaemonCapabilities {
        legacy_daemon: false,
        schema_version: v["schema_version"].as_u64().unwrap_or(0) as u32,
        relay_protocol_version: v["relay_protocol_version"].as_u64().unwrap_or(0) as u32,
        tls_providers: str_list("tls_providers"),
        tls_hybrid_groups: str_list("tls_hybrid_groups"),
        tls_hybrid_compiled: v["tls_hybrid_compiled"].as_bool().unwrap_or(false),
        peer_hybrid_carriers: str_list("peer_hybrid_carriers"),
        supports_security_floor: v["supports_security_floor"].as_bool().unwrap_or(false),
    })
}

#[cfg(test)]
fn security_floor_request(
    caps: Option<&DaemonCapabilities>,
    iface: Option<&str>,
    floor: Value,
) -> Result<Value, String> {
    let Some(caps) = caps else {
        return Err("daemon capabilities unknown; cannot write security floor safely".into());
    };
    if caps.legacy_daemon || !caps.supports_security_floor {
        return Err("daemon does not support local security floor; upgrade fluxpeer daemon first".into());
    }
    let iface = iface.ok_or_else(|| "no network selected".to_string())?;
    Ok(json!({
        "cmd": "set_security_floor",
        "iface": iface,
        "security_floor": floor,
    }))
}

async fn load(addr: String, token: String) -> Result<Snapshot, String> {
    if token.is_empty() {
        return Err("no daemon token (set FLUXPEER_DAEMON_TOKEN)".into());
    }
    let nets_v = daemon_call(addr.clone(), token.clone(), json!({"cmd": "networks"})).await?;
    if let Some(e) = nets_v.get("error").and_then(|x| x.as_str()) {
        return Err(e.to_string());
    }
    let (status_v, status_err) = match daemon_call(addr.clone(), token.clone(), json!({"cmd": "status"})).await {
        Ok(v) => {
            if let Some(e) = v.get("error").and_then(|x| x.as_str()) {
                (json!([]), Some(e.to_string()))
            } else if v.is_array() {
                (v, None)
            } else {
                (json!([]), Some("invalid status payload from daemon".into()))
            }
        }
        Err(e) => (json!([]), Some(e)),
    };
    let capabilities = parse_capabilities_response(
        daemon_call(addr, token, json!({"cmd": "capabilities"})).await,
    );
    let nets = nets_v
        .as_array()
        .map(|a| {
            a.iter()
                .map(|n| Net {
                    iface: n["iface"].as_str().unwrap_or("").to_string(),
                    control: n["control_server"].as_str().unwrap_or("").to_string(),
                    up: n["up"].as_bool().unwrap_or(false),
                    exit_node: n["exit_node"].as_bool().unwrap_or(false),
                    use_exit: n["use_exit"].as_str().unwrap_or("off").to_string(),
                    kill_switch: n["kill_switch"].as_bool().unwrap_or(false),
                    last_error: status_error(&n["last_error"]),
                    force_relay: n["force_relay"].as_bool().unwrap_or(false),
                    relay_anytls: n["relay_anytls"].as_bool().unwrap_or(false),
                    relay_bond: n["relay_bond"].as_bool().unwrap_or(false),
                })
                .collect()
        })
        .unwrap_or_default();
    let mut status = Vec::new();
    if let Some(arr) = status_v.as_array() {
        for s in arr {
            let name = s["interface"]["name"].as_str().unwrap_or("").to_string();
            let iface = Iface {
                last_error: status_error(&s["interface"]["last_error"]),
                address: s["interface"]["address"].as_str().unwrap_or("").to_string(),
                public_key: s["interface"]["public_key"].as_str().unwrap_or("").to_string(),
                listen_port: s["interface"]["listen_port"].as_u64().unwrap_or(0),
            };
            let peers = s["peers"]
                .as_array()
                .map(|ps| {
                    ps.iter()
                        .map(|p| {
                            let sec = p.get("security");
                            Peer {
                                public_key: p["public_key"].as_str().unwrap_or("").to_string(),
                                endpoint: p["endpoint"].as_str().unwrap_or("").to_string(),
                                allowed_ips: p["allowed_ips"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(", ")).unwrap_or_default(),
                                transport: p["transport"].as_str().unwrap_or("").to_string(),
                                last_handshake: p["last_handshake_unix"].as_u64().unwrap_or(0),
                                rx: p["rx_bytes"].as_u64().unwrap_or(0),
                                tx: p["tx_bytes"].as_u64().unwrap_or(0),
                                security_state: sec
                                    .and_then(|s| s.get("peer_confidentiality"))
                                    .and_then(|c| c.get("state"))
                                    .and_then(Value::as_str)
                                    .map(String::from),
                                security_reason: sec
                                    .and_then(|s| s.get("peer_confidentiality"))
                                    .and_then(|c| c.get("reason"))
                                    .and_then(Value::as_str)
                                    .map(String::from),
                                relay_link_security: sec
                                    .and_then(|s| s.get("relay_link"))
                                    .and_then(|r| r.get("state"))
                                    .and_then(Value::as_str)
                                    .map(String::from),
                            }
                        })
                        .collect()
                })
                .unwrap_or_default();
            status.push((name, Status { iface, peers }));
        }
    }
    Ok(Snapshot {
        nets,
        status,
        status_error: status_err,
        capabilities,
    })
}

// Startup failures are strings; a running engine reports structured ApplyError.
fn status_error(value: &Value) -> Option<String> {
    value.as_str().or_else(|| value.get("stderr").and_then(Value::as_str)).filter(|s| !s.is_empty()).map(String::from)
}

fn kill_switch_settings(iface: Option<&str>, enabled: bool) -> Option<Value> {
    Some(json!({"cmd":"settings", "iface":iface?, "kill_switch":enabled}))
}

/// Opting in selects an approved exit automatically; opting out restores split.
fn use_exit_settings(iface: Option<&str>, enabled: bool) -> Option<Value> {
    let iface = iface?;
    Some(json!({"cmd": "settings", "iface": iface, "use_exit": if enabled { "auto" } else { "off" }}))
}

#[cfg(test)]
mod exit_tests {
    use super::*;

    fn fixture_app() -> App {
        App { addr: String::new(), token: String::new(), lang: Lang::En, nets: vec![], status: Default::default(), selected: None,
            join_input: String::new(), msg: String::new(), action_error: None, status_error: None, capabilities: None, prev: Default::default(), rate: Default::default(),
            s_mtu: String::new(), s_dns: String::new(), s_ep: String::new(), s_exclude: String::new(), editing: None,
            editor: text_editor::Content::new(), importing: None, tray_sig: String::new(), logo: None, route: Route::default(),
            offline: false, starting: false, confirm_leave: None, logs: String::new(), logs_iface: None, launch_login: false,
            theme_mode: ThemeMode::Light, dark: false, quit: quit::QuitState::default(), adding: false, update_avail: None }
    }

    #[test]
    fn theme_mode_and_multilingual_views_render_cleanly() {
        let mut app = fixture_app();
        app.nets.push(Net { iface: "fp0".into(), control: "https://ctrl.example".into(), up: true, ..Default::default() });
        app.selected = Some("fp0".into());
        for mode in ThemeMode::ALL {
            let _ = update(&mut app, Message::SetThemeMode(mode));
            assert_eq!(app.theme_mode, mode);
            for lang in [Lang::En, Lang::Zh, Lang::Ka, Lang::Ar] {
                app.lang = lang;
                app.route = Route::Networks;
                let _ = view(&app);
                app.route = Route::Diagnostics;
                let _ = view(&app);
            }
        }
    }

    #[test]
    fn action_conflict_survives_status_refresh_until_dismissed_or_successful_retry() {
        let mut app = fixture_app();
        let message = "kill-switch active on fp0; disable it first";
        let _ = update(&mut app, Message::Acted(Err(message.into())));
        let _ = update(&mut app, Message::Loaded(Ok(Snapshot::default())));
        assert_eq!(app.action_error.as_deref(), Some(message));
        let _ = view(&app);
        let _ = update(&mut app, Message::DismissActionError);
        assert!(app.action_error.is_none());
        let _ = update(&mut app, Message::Acted(Err(message.into())));
        let _ = update(&mut app, Message::Acted(Ok("{}".into())));
        assert!(app.action_error.is_none());
    }

    #[test]
    fn kill_switch_conflict_reaches_desktop_action_error_unchanged() {
        tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(async {
            use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
            let message = "kill-switch active on fp0; disable it first";
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let addr = listener.local_addr().unwrap().to_string();
            let server = tokio::spawn(async move {
                let mut reader = BufReader::new(listener.accept().await.unwrap().0);
                let mut request = String::new(); reader.read_line(&mut request).await.unwrap();
                assert_eq!(serde_json::from_str::<Value>(&request).unwrap(), json!({"cmd":"up","iface":"fp1","auth":"test-token"}));
                let reply = json!({"status":409,"error":message});
                reader.into_inner().write_all(format!("{reply}\n").as_bytes()).await.unwrap();
            });
            assert_eq!(daemon_action(addr, "test-token".into(), json!({"cmd":"up","iface":"fp1"})).await.unwrap_err(), message);
            server.await.unwrap();
        });
    }

    #[test]
    fn blocked_carrier_dns_is_visible_for_startup_and_running_status() {
        let error = "kill_switch_dns_blocked: relay.test; connect an exit or disable kill-switch";
        assert_eq!(status_error(&json!(error)).as_deref(), Some(error));
        assert_eq!(status_error(&json!({"command":["kill-switch", "DNS"], "stderr":error})).as_deref(), Some(error));
        assert_eq!(status_error(&Value::Null), None);
        assert_eq!(status_error(&json!({})), None);
    }

    #[test]
    fn kill_switch_only_changes_the_selected_network_local_policy() {
        assert_eq!(kill_switch_settings(None, true), None);
        assert_eq!(kill_switch_settings(Some("fp0"), true), Some(json!({"cmd":"settings", "iface":"fp0", "kill_switch":true})));
        assert_eq!(kill_switch_settings(Some("fp1"), false), Some(json!({"cmd":"settings", "iface":"fp1", "kill_switch":false})));
    }

    #[test]
    fn consumer_toggle_without_selection_never_builds_a_request() {
        assert_eq!(use_exit_settings(None, true), None);
        assert_eq!(use_exit_settings(None, false), None);
    }

    #[test]
    fn consumer_toggle_only_sets_use_exit_for_selected_network() {
        assert_eq!(use_exit_settings(Some("fp0"), true), Some(json!({"cmd": "settings", "iface": "fp0", "use_exit": "auto"})));
        assert_eq!(use_exit_settings(Some("fp1"), false), Some(json!({"cmd": "settings", "iface": "fp1", "use_exit": "off"})));
    }

    #[test]
    fn load_surfaces_status_error_and_handles_legacy_or_modern_capabilities() {
        tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(async {
            use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

            // 1. Legacy daemon: status returns error, capabilities returns unknown cmd.
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let addr = listener.local_addr().unwrap().to_string();
            let server = tokio::spawn(async move {
                for _ in 0..3 {
                    let mut reader = BufReader::new(listener.accept().await.unwrap().0);
                    let mut line = String::new();
                    reader.read_line(&mut line).await.unwrap();
                    let req: Value = serde_json::from_str(&line).unwrap();
                    let reply = match req["cmd"].as_str().unwrap() {
                        "networks" => json!([{"iface": "fp0", "control_server": "https://ctrl.example", "up": true}]),
                        "status" => json!({"error": "status socket unreachable"}),
                        "capabilities" => json!({"error": "unknown cmd: capabilities"}),
                        other => panic!("unexpected cmd: {other}"),
                    };
                    reader.into_inner().write_all(format!("{reply}\n").as_bytes()).await.unwrap();
                }
            });

            let snap = load(addr, "tok".into()).await.unwrap();
            assert_eq!(snap.status_error.as_deref(), Some("status socket unreachable"));
            let caps = snap.capabilities.expect("legacy capabilities parsed");
            assert!(caps.legacy_daemon);
            assert!(!caps.supports_security_floor);
            assert!(security_floor_request(Some(&caps), Some("fp0"), json!({})).is_err());
            server.await.unwrap();

            // 2. Modern daemon: status includes peer security snapshot, capabilities advertises floor support.
            let listener2 = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let addr2 = listener2.local_addr().unwrap().to_string();
            let server2 = tokio::spawn(async move {
                for _ in 0..3 {
                    let mut reader = BufReader::new(listener2.accept().await.unwrap().0);
                    let mut line = String::new();
                    reader.read_line(&mut line).await.unwrap();
                    let req: Value = serde_json::from_str(&line).unwrap();
                    let reply = match req["cmd"].as_str().unwrap() {
                        "networks" => json!([{"iface": "fp0", "control_server": "https://ctrl.example", "up": true}]),
                        "status" => json!([{
                            "interface": {"name": "fp0", "address": "10.0.0.1/24", "public_key": "aa", "listen_port": 51820},
                            "peers": [{
                                "public_key": "bb",
                                "endpoint": "1.2.3.4:51820",
                                "allowed_ips": ["10.0.0.2/32"],
                                "transport": "relay-anytls",
                                "last_handshake_unix": 1700000000,
                                "rx_bytes": 100,
                                "tx_bytes": 200,
                                "security": {
                                    "peer_confidentiality": {"state": "blocked", "reason": "peer_hybrid_unsupported"},
                                    "relay_link": {"state": "hybrid-active"}
                                }
                            }]
                        }]),
                        "capabilities" => json!({
                            "schema_version": 1,
                            "relay_protocol_version": 2,
                            "tls_providers": ["ring"],
                            "tls_hybrid_groups": [],
                            "tls_hybrid_compiled": false,
                            "peer_hybrid_carriers": [],
                            "supports_security_floor": true
                        }),
                        other => panic!("unexpected cmd: {other}"),
                    };
                    reader.into_inner().write_all(format!("{reply}\n").as_bytes()).await.unwrap();
                }
            });

            let snap2 = load(addr2, "tok".into()).await.unwrap();
            assert!(snap2.status_error.is_none());
            let caps2 = snap2.capabilities.expect("modern capabilities parsed");
            assert!(!caps2.legacy_daemon);
            assert!(caps2.supports_security_floor);
            assert_eq!(caps2.relay_protocol_version, 2);
            assert!(caps2.peer_hybrid_carriers.is_empty());
            assert!(security_floor_request(Some(&caps2), Some("fp0"), json!({"peer_confidentiality": "hybrid-preferred"})).is_ok());
            let peer = &snap2.status[0].1.peers[0];
            assert_eq!(peer.security_state.as_deref(), Some("blocked"));
            assert_eq!(peer.security_reason.as_deref(), Some("peer_hybrid_unsupported"));
            assert_eq!(peer.relay_link_security.as_deref(), Some("hybrid-active"));
            server2.await.unwrap();
        });
    }

    #[test]
    fn wg_import_surfaces_preshared_key_warning_in_form_without_leaking_secret() {
        let secret_psk = "AwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwM=";
        let wg_text = format!(
            "[Interface]\nPrivateKey = AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE=\nAddress = 10.0.0.1/24\n\n[Peer]\nPublicKey = AgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgI=\nPresharedKey = {secret_psk}\nAllowedIPs = 10.0.0.2/32\n"
        );
        let mut app = fixture_app();
        let _ = update(&mut app, Message::Imported(Some(wg_text)));
        let form = app.importing.as_ref().unwrap_or_else(|| panic!("import form did not open; msg={}", app.msg));
        assert!(!form.warnings.is_empty(), "PresharedKey warning must be preserved");
        for w in &form.warnings {
            assert!(!w.contains(secret_psk), "warning must never leak PresharedKey value");
        }
        let _ = view(&app);
    }
}

#[cfg(test)]
mod quit_rpc_tests {
    use super::*;
    #[test]
    fn quit_rpc_checks_token_and_does_not_accept_errors_or_missing_ack() {
        tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(async {
            use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
            for (reply, succeeds) in [(json!({"ok":true,"shutdown":true}), true),
                (json!({"error":"cleanup failed"}), false),
                (json!({"error":"fp0: forced termination; network cleanup may be incomplete"}), false),
                (json!({"ok":true}), false)] {
                let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
                let addr = listener.local_addr().unwrap().to_string();
                let server = tokio::spawn(async move {
                    let mut reader = BufReader::new(listener.accept().await.unwrap().0);
                    let mut request = String::new(); reader.read_line(&mut request).await.unwrap();
                    assert_eq!(serde_json::from_str::<Value>(&request).unwrap(), json!({"cmd":"shutdown","auth":"test-token"}));
                    reader.into_inner().write_all(format!("{reply}\n").as_bytes()).await.unwrap();
                });
                assert_eq!(disconnect_for_quit(addr, "test-token".into()).await.is_ok(), succeeds);
                server.await.unwrap();
            }
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let addr = listener.local_addr().unwrap().to_string(); drop(listener);
            assert!(disconnect_for_quit(addr, "test-token".into()).await.is_err());
        });
    }
}
