use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui;

use crate::model::Snapshot;
use crate::qr::{self, QrMatrix};
use crate::scripts;
use crate::theme::THEMES;
use crate::ui;

/// Standard Windows Mobile Hotspot limit, and the "bump it up" limit.
pub const MAX_PEERS_STANDARD: u32 = 8;
pub const MAX_PEERS_BUMPED: u32 = 12;

/// Length of the first-start animation.
const INTRO_MS: u64 = 1700;

/// Window lifecycle for the fullscreen mode: a centred window plays the intro,
/// then the app switches to fullscreen (with a manual borderless fallback for
/// shells that ignore the fullscreen request).
#[derive(PartialEq)]
enum WindowStage {
    Centered,
    Fullscreen,
    Done,
}

/// A settings change requested from the settings overlay.
#[derive(Debug, Clone)]
pub enum Action {
    SetSsid(String),
    SetPassword(String),
    SetMaxPeers(u32),
    /// "on" | "off"
    SetEnabled(String),
    /// "on" | "off" (strips the machine down to hotspot duty)
    SetUltra(String),
}

pub struct ApplyOutcome {
    pub ok: bool,
    pub message: String,
    pub snapshot: Option<Snapshot>,
}

pub struct ShowspotApp {
    pub snapshot: Snapshot,
    pub last_error: Option<String>,
    pub windowed: bool,

    pub theme_index: usize,
    pub qr: Option<QrMatrix>,
    qr_payload: String,

    pub settings_open: bool,
    pub edit_ssid: String,
    pub edit_password: String,
    pub edit_max: u32,
    pub applying: bool,
    pub apply_message: Option<(bool, String)>,
    pub ultra_armed: bool,
    pub ultra_armed_at: Option<Instant>,
    ultra_on_start: bool,
    ultra_started: bool,

    poll_rx: Receiver<Result<Snapshot, String>>,
    apply_rx: Receiver<ApplyOutcome>,
    apply_tx: Sender<ApplyOutcome>,
    ctx: egui::Context,

    started_at: Instant,
    window_stage: WindowStage,
    centered: bool,
    fullscreen_started: Option<Instant>,
    intro_skipped: bool,
    last_input: Instant,
    cursor_hidden: bool,
}

fn config_path() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA")?;
    Some(PathBuf::from(base).join("Showspot").join("config.json"))
}

fn load_theme_index() -> usize {
    let Some(path) = config_path() else { return 0 };
    let Ok(raw) = std::fs::read_to_string(path) else { return 0 };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&raw) else { return 0 };
    let id = value.get("theme").and_then(|v| v.as_str()).unwrap_or("");
    THEMES.iter().position(|t| t.id == id).unwrap_or(0)
}

fn save_theme_index(index: usize) {
    let Some(path) = config_path() else { return };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let id = THEMES.get(index).map(|t| t.id).unwrap_or("sunset");
    let _ = std::fs::write(path, format!("{{\"theme\":\"{id}\"}}\n"));
}

impl ShowspotApp {
    pub fn new(cc: &eframe::CreationContext<'_>, windowed: bool, ultra: bool) -> Self {
        crate::fonts::install(&cc.egui_ctx);
        keep_awake();

        let (poll_tx, poll_rx) = channel::<Result<Snapshot, String>>();
        let poll_ctx = cc.egui_ctx.clone();
        thread::spawn(move || loop {
            let result = scripts::run_collect();
            if poll_tx.send(result).is_err() {
                break;
            }
            // Wake the UI even if the window manager is not giving us timers.
            poll_ctx.request_repaint();
            thread::sleep(Duration::from_millis(2500));
        });

        let (apply_tx, apply_rx) = channel::<ApplyOutcome>();

        Self {
            snapshot: Snapshot::default(),
            last_error: None,
            windowed,
            theme_index: load_theme_index(),
            qr: None,
            qr_payload: String::new(),
            settings_open: false,
            edit_ssid: String::new(),
            edit_password: String::new(),
            edit_max: 8,
            applying: false,
            apply_message: None,
            ultra_armed: false,
            ultra_armed_at: None,
            ultra_on_start: ultra,
            ultra_started: false,
            poll_rx,
            apply_rx,
            apply_tx,
            ctx: cc.egui_ctx.clone(),
            started_at: Instant::now(),
            window_stage: WindowStage::Centered,
            centered: false,
            fullscreen_started: None,
            intro_skipped: false,
            last_input: Instant::now(),
            cursor_hidden: false,
        }
    }

    /// Length of the intro in ms; `SHOWSPOT_INTRO_MS` lets screenshots/tests
    /// stretch or disable it (0 = off).
    fn intro_total_ms() -> u64 {
        std::env::var("SHOWSPOT_INTRO_MS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(INTRO_MS)
    }

    /// 0..1 progress of the first-start animation; None once it is over or skipped.
    pub fn intro_progress(&self) -> Option<f32> {
        if self.intro_skipped {
            return None;
        }
        let total = Self::intro_total_ms();
        if total == 0 {
            return None;
        }
        let ms = self.started_at.elapsed().as_millis() as u64;
        if ms >= total {
            return None;
        }
        Some((ms as f32 / total as f32).clamp(0.0, 1.0))
    }

    pub fn skip_intro(&mut self) {
        self.intro_skipped = true;
    }

    /// Window choreography for the fullscreen mode:
    ///   1. spawn as a centred window (design aspect) while the intro plays,
    ///   2. switch to fullscreen once the intro ends,
    ///   3. if the shell ignores the fullscreen request, cover the monitor
    ///      manually (borderless, always on top) — trust the covered rect, not
    ///      the fullscreen flag.
    fn setup_window(&mut self, ctx: &egui::Context) {
        if matches!(self.window_stage, WindowStage::Done) {
            return;
        }
        let (inner_rect, monitor) = ctx.input(|i| {
            let viewport = i.viewport();
            (viewport.inner_rect, viewport.monitor_size)
        });

        // Safety valve: never stay in a setup stage longer than the intro + 4s.
        if self.started_at.elapsed() > Duration::from_millis(4000 + Self::intro_total_ms()) {
            self.window_stage = WindowStage::Done;
            return;
        }

        if self.windowed {
            // Plain window mode: just centre the window once.
            if !self.centered {
                if let (Some(rect), Some(mon)) = (inner_rect, monitor) {
                    if mon.x > 1.0 && mon.y > 1.0 {
                        let w = rect.width().min(mon.x);
                        let h = rect.height().min(mon.y);
                        let x = ((mon.x - w) * 0.5).max(0.0);
                        let y = ((mon.y - h) * 0.5).max(0.0);
                        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(x, y)));
                        self.centered = true;
                        self.window_stage = WindowStage::Done;
                    }
                }
            }
            ctx.request_repaint_after(Duration::from_millis(120));
            return;
        }

        match self.window_stage {
            WindowStage::Centered => {
                if !self.centered {
                    if let Some(mon) = monitor {
                        if mon.x > 1.0 && mon.y > 1.0 {
                            let w = (mon.x * 0.62).clamp(640.0, 1120.0);
                            let h = (w * 562.0 / 1000.0).min(mon.y * 0.9);
                            let x = ((mon.x - w) * 0.5).max(0.0);
                            let y = ((mon.y - h) * 0.5).max(0.0);
                            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::Vec2::new(w, h)));
                            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(x, y)));
                            self.centered = true;
                        }
                    }
                }
                if self.intro_progress().is_none() {
                    // Intro done (or skipped): take over the screen.
                    ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
                    self.fullscreen_started = Some(Instant::now());
                    self.window_stage = WindowStage::Fullscreen;
                }
            }
            WindowStage::Fullscreen => {
                if let (Some(rect), Some(mon)) = (inner_rect, monitor) {
                    if mon.x > 1.0 && mon.y > 1.0 && rect.width() >= mon.x - 1.0 && rect.height() >= mon.y - 1.0 {
                        self.window_stage = WindowStage::Done;
                        return;
                    }
                }
                let started = self.fullscreen_started.unwrap_or_else(Instant::now);
                if started.elapsed() > Duration::from_millis(1200) {
                    if let Some(mon) = monitor {
                        if mon.x > 1.0 && mon.y > 1.0 {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(false));
                            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop));
                            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(0.0, 0.0)));
                            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(mon));
                            self.window_stage = WindowStage::Done;
                        }
                    }
                }
            }
            WindowStage::Done => {}
        }
        ctx.request_repaint_after(Duration::from_millis(120));
    }

    pub fn current_theme(&self) -> &'static crate::theme::Theme {
        &THEMES[self.theme_index % THEMES.len()]
    }

    pub fn set_theme(&mut self, index: usize) {
        self.theme_index = index % THEMES.len();
        save_theme_index(self.theme_index);
    }

    pub fn open_settings(&mut self) {
        self.settings_open = true;
        self.apply_message = None;
        self.edit_ssid = self.snapshot.hotspot.ssid.clone();
        self.edit_password = self.snapshot.hotspot.passphrase.clone();
        self.edit_max = if self.snapshot.hotspot.max_clients > 0 {
            self.snapshot.hotspot.max_clients
        } else {
            8
        };
    }

    pub fn start_apply(&mut self, actions: Vec<Action>) {
        if self.applying || actions.is_empty() {
            return;
        }
        self.applying = true;
        self.apply_message = None;
        let tx = self.apply_tx.clone();
        let ctx = self.ctx.clone();
        thread::spawn(move || {
            let mut ok = true;
            let mut messages: Vec<String> = Vec::new();
            for action in actions {
                match scripts::run_action(&action) {
                    Ok(result) => {
                        if !result.ok {
                            ok = false;
                        }
                        let mut msg = result.message;
                        if result.ok && !result.registry_written && !result.registry_error.is_empty() {
                            msg.push_str(" (registry value not written - run Showspot as admin to mirror it)");
                        }
                        if !msg.is_empty() {
                            messages.push(msg);
                        }
                    }
                    Err(err) => {
                        ok = false;
                        messages.push(err);
                    }
                }
            }
            let snapshot = scripts::run_collect().ok();
            let _ = tx.send(ApplyOutcome {
                ok,
                message: messages.join("  "),
                snapshot,
            });
            ctx.request_repaint();
        });
    }

    /// Applies whatever the user edited in the settings overlay.
    pub fn apply_edits(&mut self) {
        let mut actions = Vec::new();
        let ssid = self.edit_ssid.trim().to_string();
        let password = self.edit_password.trim().to_string();
        if ssid != self.snapshot.hotspot.ssid {
            actions.push(Action::SetSsid(ssid));
        }
        if password != self.snapshot.hotspot.passphrase {
            actions.push(Action::SetPassword(password));
        }
        if self.edit_max != self.snapshot.hotspot.max_clients {
            actions.push(Action::SetMaxPeers(
                self.edit_max.clamp(1, MAX_PEERS_BUMPED),
            ));
        }
        if actions.is_empty() {
            self.apply_message = Some((true, "Nothing changed.".into()));
            return;
        }
        self.start_apply(actions);
    }
}
impl ShowspotApp {
    fn pump(&mut self) {
        while let Ok(result) = self.poll_rx.try_recv() {
            match result {
                Ok(snapshot) => {
                    self.last_error = None;
                    if snapshot.generated_at != self.snapshot.generated_at {
                        self.snapshot = snapshot;
                    }
                }
                Err(err) => self.last_error = Some(err),
            }
        }
        while let Ok(outcome) = self.apply_rx.try_recv() {
            self.applying = false;
            self.apply_message = Some((outcome.ok, outcome.message));
            if let Some(snapshot) = outcome.snapshot {
                self.snapshot = snapshot;
            }
            if outcome.ok {
                self.edit_ssid = self.snapshot.hotspot.ssid.clone();
                self.edit_password = self.snapshot.hotspot.passphrase.clone();
                if self.snapshot.hotspot.max_clients > 0 {
                    self.edit_max = self.snapshot.hotspot.max_clients;
                }
            }
        }
        let payload = self.snapshot.hotspot.qr_payload.clone();
        if payload != self.qr_payload {
            self.qr = qr::build(&payload);
            self.qr_payload = payload;
        }
    }
}

impl eframe::App for ShowspotApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.setup_window(ctx);
        self.pump();

        if self.intro_progress().is_some() {
            // The first-start animation can be skipped with any key or click.
            let pressed = ctx.input(|i| {
                i.pointer.any_pressed()
                    || i.key_pressed(egui::Key::Escape)
                    || i.key_pressed(egui::Key::Space)
                    || i.key_pressed(egui::Key::Enter)
            });
            if pressed {
                self.skip_intro();
            }
            ctx.request_repaint();
        } else if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.settings_open {
                self.settings_open = false;
            } else if self.snapshot.status.ultra_active {
                // Never exit while ultra mode is on: open settings so the user
                // can leave ultra mode (which restores apps/services/explorer).
                self.open_settings();
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }

        // Ultra-mode arming expires after 8 s, and --ultra engages once on launch.
        if self.ultra_armed {
            if let Some(t0) = self.ultra_armed_at {
                if t0.elapsed() > Duration::from_secs(8) {
                    self.ultra_armed = false;
                }
            }
        }
        if self.ultra_on_start
            && !self.ultra_started
            && !self.applying
            && self.intro_progress().is_none()
            && !self.snapshot.generated_at.is_empty()
        {
            self.ultra_started = true;
            self.start_apply(vec![Action::SetUltra("on".to_string())]);
        }

        // Idle polish: hide the mouse cursor on the fullscreen dashboard after 4s without input.
        let active = ctx.input(|i| {
            i.pointer.delta() != egui::Vec2::ZERO || i.pointer.any_pressed() || !i.events.is_empty()
        });
        if active {
            self.last_input = Instant::now();
        }
        let want_hidden = !self.windowed
            && matches!(self.window_stage, WindowStage::Done)
            && !self.settings_open
            && self.intro_progress().is_none()
            && self.last_input.elapsed() > Duration::from_secs(4);
        if want_hidden != self.cursor_hidden {
            self.cursor_hidden = want_hidden;
            ctx.send_viewport_cmd(egui::ViewportCommand::CursorVisible(!want_hidden));
        }

        ui::draw(self, ctx);
        ctx.request_repaint_after(Duration::from_millis(400));
    }
}

#[link(name = "kernel32")]
extern "system" {
    fn SetThreadExecutionState(flags: u32) -> u32;
}

/// Keeps the display awake while the idle dashboard is on screen.
fn keep_awake() {
    const ES_CONTINUOUS: u32 = 0x8000_0000;
    const ES_SYSTEM_REQUIRED: u32 = 0x0000_0001;
    const ES_DISPLAY_REQUIRED: u32 = 0x0000_0002;
    unsafe {
        SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED);
    }
}
