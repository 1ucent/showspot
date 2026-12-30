#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod payload_gen {
    include!(concat!(env!("OUT_DIR"), "/payload_gen.rs"));
}

use std::path::PathBuf;
use std::process::Command;

use payload_gen::PAYLOAD;

const VERSION: &str = env!("CARGO_PKG_VERSION");
const UNINSTALL_PS1: &str = include_str!("../assets/uninstall.ps1");
const FONT_HEADING: &[u8] = include_bytes!("../../assets/fonts/Anton-Regular.ttf");
const FONT_BODY: &[u8] = include_bytes!("../../assets/fonts/BarlowCondensed-Regular.ttf");
const FONT_MEDIUM: &[u8] = include_bytes!("../../assets/fonts/BarlowCondensed-Medium.ttf");

struct Plan {
    dir: PathBuf,
    desktop: bool,
    startup: bool,
    launch: bool,
}

fn default_dir() -> PathBuf {
    match std::env::var_os("LOCALAPPDATA") {
        Some(base) => PathBuf::from(base).join("Programs").join("Showspot"),
        None => PathBuf::from("Showspot"),
    }
}

fn ps_quote(value: &str) -> String {
    value.replace('\'', "''")
}

/// PowerShell snippet: Start Menu + optional desktop shortcuts, Apps & Features
/// registration, optional "start with Windows" entry.
fn helper_script(plan: &Plan) -> String {
    let dir = ps_quote(&plan.dir.display().to_string());
    let desktop = if plan.desktop { "$true" } else { "$false" };
    let startup = if plan.startup { "$true" } else { "$false" };
    format!(
        r#"$ErrorActionPreference = 'Stop'
$dir = '{dir}'
$exe = Join-Path $dir 'showspot.exe'
$uninstall = Join-Path $dir 'uninstall.ps1'
$desktop = {desktop}
$startup = {startup}
$shell = New-Object -ComObject WScript.Shell

$startMenu = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs'
if (-not (Test-Path $startMenu)) {{ New-Item -ItemType Directory -Path $startMenu -Force | Out-Null }}

$lnk = $shell.CreateShortcut((Join-Path $startMenu 'Showspot.lnk'))
$lnk.TargetPath = $exe
$lnk.WorkingDirectory = $dir
$lnk.IconLocation = "$exe,0"
$lnk.Description = 'Showspot hotspot dashboard'
$lnk.Save()

$lnk = $shell.CreateShortcut((Join-Path $startMenu 'Uninstall Showspot.lnk'))
$lnk.TargetPath = 'powershell.exe'
$lnk.Arguments = '-NoProfile -ExecutionPolicy Bypass -File "' + $uninstall + '"'
$lnk.WorkingDirectory = $dir
$lnk.IconLocation = "$exe,0"
$lnk.Save()

if ($desktop) {{
    $deskDir = [Environment]::GetFolderPath('Desktop')
    $lnk = $shell.CreateShortcut((Join-Path $deskDir 'Showspot.lnk'))
    $lnk.TargetPath = $exe
    $lnk.WorkingDirectory = $dir
    $lnk.IconLocation = "$exe,0"
    $lnk.Description = 'Showspot hotspot dashboard'
    $lnk.Save()
}}

$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Showspot'
New-Item -Path $key -Force | Out-Null
Set-ItemProperty -Path $key -Name DisplayName -Value 'Showspot'
Set-ItemProperty -Path $key -Name DisplayVersion -Value '{version}'
Set-ItemProperty -Path $key -Name Publisher -Value 'lucent'
Set-ItemProperty -Path $key -Name DisplayIcon -Value $exe
Set-ItemProperty -Path $key -Name InstallLocation -Value $dir
Set-ItemProperty -Path $key -Name UninstallString -Value ('powershell.exe -NoProfile -ExecutionPolicy Bypass -File "' + $uninstall + '"')
Set-ItemProperty -Path $key -Name NoModify -Value 1 -Type DWord
Set-ItemProperty -Path $key -Name NoRepair -Value 1 -Type DWord

$runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
if ($startup) {{
    Set-ItemProperty -Path $runKey -Name 'Showspot' -Value ('"' + $exe + '"')
}} else {{
    Remove-ItemProperty -Path $runKey -Name 'Showspot' -ErrorAction SilentlyContinue
}}
"#,
        dir = dir,
        desktop = desktop,
        startup = startup,
        version = VERSION,
    )
}
fn run_install(plan: &Plan, mut log: impl FnMut(String)) -> Result<(), String> {
    if PAYLOAD.is_empty() {
        return Err("installer payload is empty (rebuild it with tools/package.ps1)".to_string());
    }
    log(format!("Installing Showspot {VERSION} to {}", plan.dir.display()));
    std::fs::create_dir_all(&plan.dir).map_err(|e| format!("cannot create install folder: {e}"))?;
    for (rel, bytes) in PAYLOAD {
        let target = plan.dir.join(rel);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("cannot create folder for {rel}: {e}"))?;
        }
        std::fs::write(&target, bytes).map_err(|e| format!("cannot write {rel}: {e}"))?;
    }
    log(format!("Copied {} files", PAYLOAD.len()));
    std::fs::write(plan.dir.join("uninstall.ps1"), UNINSTALL_PS1)
        .map_err(|e| format!("cannot write uninstall.ps1: {e}"))?;

    log("Creating shortcuts and registry entries".to_string());
    let script = helper_script(plan);
    let tmp = std::env::temp_dir().join(format!("showspot-setup-{}.ps1", std::process::id()));
    std::fs::write(&tmp, script).map_err(|e| format!("cannot write helper script: {e}"))?;
    let output = Command::new("powershell.exe")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(&tmp)
        .output()
        .map_err(|e| format!("could not start PowerShell: {e}"))?;
    let _ = std::fs::remove_file(&tmp);
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(format!("shortcut/registry step failed: {err}"));
    }
    log("Shortcuts and uninstall entry ready".to_string());

    if plan.launch {
        let exe = plan.dir.join("showspot.exe");
        Command::new(&exe)
            .spawn()
            .map_err(|e| format!("could not launch Showspot: {e}"))?;
        log("Showspot launched".to_string());
    }
    log("Installation complete".to_string());
    Ok(())
}

#[derive(Default)]
struct Args {
    silent: bool,
    dir: Option<String>,
    desktop: bool,
    startup: bool,
    launch: bool,
    log: Option<PathBuf>,
}

fn parse_args() -> Args {
    let mut args = Args::default();
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < raw.len() {
        match raw[i].as_str() {
            "--silent" | "-s" => args.silent = true,
            "--desktop" => args.desktop = true,
            "--startup" => args.startup = true,
            "--launch" => args.launch = true,
            "--dir" => {
                i += 1;
                if i < raw.len() {
                    args.dir = Some(raw[i].clone());
                }
            }
            "--log" => {
                i += 1;
                if i < raw.len() {
                    args.log = Some(PathBuf::from(&raw[i]));
                }
            }
            _ => {}
        }
        i += 1;
    }
    args
}
use std::sync::mpsc::{channel, Receiver};
use std::thread;
use std::time::Duration;

use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Painter, Pos2, Rect, Sense,
    Stroke, StrokeKind, Ui, Vec2,
};

enum Msg {
    Log(String),
    Done(Result<(), String>),
}

struct SetupApp {
    dir: String,
    desktop: bool,
    startup: bool,
    launch: bool,
    running: bool,
    installed: bool,
    logs: Vec<String>,
    rx: Option<Receiver<Msg>>,
}

fn fam(name: &str) -> FontFamily {
    FontFamily::Name(name.to_owned().into())
}

fn register_fonts(ctx: &egui::Context) {
    use egui::{FontData, FontDefinitions};
    use std::sync::Arc;
    let mut fonts = FontDefinitions::default();
    let fallback = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    for (key, family, bytes) in [
        ("ss-heading", "ss-heading", FONT_HEADING),
        ("ss-body", "ss-body", FONT_BODY),
        ("ss-medium", "ss-medium", FONT_MEDIUM),
    ] {
        fonts
            .font_data
            .insert(key.to_string(), Arc::new(FontData::from_owned(bytes.to_vec())));
        let mut chain = vec![key.to_string()];
        chain.extend(fallback.iter().cloned());
        fonts.families.insert(FontFamily::Name(family.into()), chain);
    }
    ctx.set_fonts(fonts);
}

impl SetupApp {
    fn new(cc: &eframe::CreationContext<'_>, args: Args) -> Self {
        register_fonts(&cc.egui_ctx);
        Self {
            dir: args
                .dir
                .unwrap_or_else(|| default_dir().display().to_string()),
            desktop: args.desktop,
            startup: args.startup,
            launch: args.launch,
            running: false,
            installed: false,
            logs: vec![format!("Showspot {VERSION} setup - ready.")],
            rx: None,
        }
    }

    fn plan(&self) -> Plan {
        Plan {
            dir: PathBuf::from(self.dir.trim()),
            desktop: self.desktop,
            startup: self.startup,
            launch: self.launch,
        }
    }

    fn start(&mut self, ctx: &egui::Context) {
        if self.running {
            return;
        }
        self.running = true;
        self.installed = false;
        let plan = self.plan();
        let (tx, rx) = channel::<Msg>();
        self.rx = Some(rx);
        let ctx = ctx.clone();
        thread::spawn(move || {
            let tx_log = tx.clone();
            let ctx_log = ctx.clone();
            let result = run_install(&plan, move |line| {
                let _ = tx_log.send(Msg::Log(line));
                ctx_log.request_repaint();
            });
            let _ = tx.send(Msg::Done(result));
            ctx.request_repaint();
        });
    }

    fn pump(&mut self) {
        let mut finished: Option<Result<(), String>> = None;
        if let Some(rx) = &self.rx {
            while let Ok(msg) = rx.try_recv() {
                match msg {
                    Msg::Log(line) => self.logs.push(line),
                    Msg::Done(result) => finished = Some(result),
                }
            }
        }
        if let Some(result) = finished {
            self.rx = None;
            self.running = false;
            match result {
                Ok(()) => self.installed = true,
                Err(err) => self.logs.push(format!("Error: {err}")),
            }
        }
    }
}
impl eframe::App for SetupApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.pump();
        if self.running {
            ctx.request_repaint_after(Duration::from_millis(80));
        }
        draw(self, ctx);
    }
}

fn lerp(a: [f32; 3], b: [f32; 3], t: f32) -> Color32 {
    Color32::from_rgb(
        (a[0] + (b[0] - a[0]) * t).round() as u8,
        (a[1] + (b[1] - a[1]) * t).round() as u8,
        (a[2] + (b[2] - a[2]) * t).round() as u8,
    )
}

fn checkbox(ui: &Ui, painter: &Painter, origin: Pos2, x: f32, y: f32, label: &str, value: &mut bool) {
    let box_rect = Rect::from_min_size(origin + Vec2::new(x, y), Vec2::splat(20.0));
    let hit = ui.interact(
        Rect::from_min_size(origin + Vec2::new(x, y - 3.0), Vec2::new(400.0, 26.0)),
        ui.make_persistent_id(("ss-cb", label)),
        Sense::click(),
    );
    let white = Color32::from_rgb(255, 255, 255);
    let fill = if *value {
        Color32::from_rgb(250, 250, 253)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 24)
    };
    painter.rect_filled(box_rect, CornerRadius::same(5), fill);
    painter.rect_stroke(
        box_rect,
        CornerRadius::same(5),
        Stroke::new(1.4_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 130)),
        StrokeKind::Inside,
    );
    if *value {
        let dark = Color32::from_rgb(20, 20, 24);
        painter.line_segment(
            [origin + Vec2::new(x + 4.5, y + 10.5), origin + Vec2::new(x + 8.5, y + 14.5)],
            Stroke::new(2.4_f32, dark),
        );
        painter.line_segment(
            [origin + Vec2::new(x + 8.5, y + 14.5), origin + Vec2::new(x + 15.5, y + 5.5)],
            Stroke::new(2.4_f32, dark),
        );
    }
    painter.text(
        origin + Vec2::new(x + 30.0, y + 10.0),
        Align2::LEFT_CENTER,
        label,
        FontId::new(17.0, fam("ss-medium")),
        white,
    );
    if hit.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if hit.clicked() {
        *value = !*value;
    }
}

fn button(
    ui: &Ui,
    painter: &Painter,
    rect: Rect,
    label: &str,
    family: &str,
    size: f32,
    primary: bool,
    enabled: bool,
) -> bool {
    let hit = ui.interact(rect, ui.make_persistent_id(("ss-btn", label)), Sense::click());
    let (fill, text) = if primary {
        if !enabled {
            (
                Color32::from_rgba_unmultiplied(255, 255, 255, 40),
                Color32::from_rgba_unmultiplied(255, 255, 255, 130),
            )
        } else if hit.hovered() {
            (Color32::from_rgb(232, 232, 240), Color32::from_rgb(20, 20, 24))
        } else {
            (Color32::from_rgb(250, 250, 253), Color32::from_rgb(20, 20, 24))
        }
    } else if hit.hovered() {
        (
            Color32::from_rgba_unmultiplied(255, 255, 255, 60),
            Color32::from_rgb(255, 255, 255),
        )
    } else {
        (
            Color32::from_rgba_unmultiplied(255, 255, 255, 26),
            Color32::from_rgb(255, 255, 255),
        )
    };
    painter.rect_filled(rect, CornerRadius::same(12), fill);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::new(size, fam(family)),
        text,
    );
    if enabled {
        if hit.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if hit.clicked() {
            return true;
        }
    }
    false
}
fn draw(app: &mut SetupApp, ctx: &egui::Context) {
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE)
        .show(ctx, |ui| {
            let painter = ui.painter().clone();
            let rect = ui.max_rect();
            let origin = rect.min;

            // sunset gradient background
            let bands = 64;
            for i in 0..bands {
                let t = i as f32 / (bands - 1) as f32;
                let y0 = rect.top() + rect.height() * (i as f32 / bands as f32);
                let y1 = rect.top() + rect.height() * ((i + 1) as f32 / bands as f32);
                painter.rect_filled(
                    Rect::from_min_max(Pos2::new(rect.left(), y0), Pos2::new(rect.right(), y1 + 1.0)),
                    0.0,
                    lerp([247.0, 210.0, 110.0], [239.0, 106.0, 75.0], t),
                );
            }
            let white = Color32::from_rgb(255, 255, 255);
            let dim = Color32::from_rgba_unmultiplied(255, 255, 255, 190);

            painter.text(
                origin + Vec2::new(28.0, 20.0),
                Align2::LEFT_TOP,
                "SHOWSPOT SETUP",
                FontId::new(46.0, fam("ss-heading")),
                white,
            );
            painter.text(
                origin + Vec2::new(30.0, 76.0),
                Align2::LEFT_TOP,
                format!("v{VERSION}  -  installs for this user, no admin needed"),
                FontId::new(15.0, fam("ss-medium")),
                dim,
            );

            // options card
            let card = Rect::from_min_size(origin + Vec2::new(24.0, 104.0), Vec2::new(632.0, 234.0));
            painter.rect_filled(card, CornerRadius::same(16), Color32::from_rgba_unmultiplied(18, 18, 24, 235));
            painter.rect_stroke(
                card,
                CornerRadius::same(16),
                Stroke::new(1.2_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 36)),
                StrokeKind::Inside,
            );

            painter.text(
                origin + Vec2::new(44.0, 118.0),
                Align2::LEFT_TOP,
                "INSTALL LOCATION",
                FontId::new(12.5, fam("ss-medium")),
                dim,
            );
            let edit_rect = Rect::from_min_size(origin + Vec2::new(44.0, 136.0), Vec2::new(592.0, 32.0));
            painter.rect_filled(edit_rect, CornerRadius::same(8), Color32::from_rgba_unmultiplied(255, 255, 255, 20));
            let _ = ui.put(
                edit_rect.shrink2(Vec2::new(10.0, 5.0)),
                egui::TextEdit::singleline(&mut app.dir)
                    .font(FontId::new(16.0, fam("ss-medium")))
                    .text_color(white)
                    .frame(false)
                    .desired_width(f32::INFINITY),
            );

            checkbox(ui, &painter, origin, 44.0, 188.0, "Desktop shortcut", &mut app.desktop);
            checkbox(ui, &painter, origin, 44.0, 218.0, "Start Showspot when I sign in", &mut app.startup);
            checkbox(ui, &painter, origin, 44.0, 248.0, "Launch Showspot after install", &mut app.launch);
            painter.text(
                origin + Vec2::new(44.0, 286.0),
                Align2::LEFT_TOP,
                "Start with Windows opens the fullscreen dashboard at sign-in (Esc quits it).",
                FontId::new(13.0, fam("ss-body")),
                dim,
            );
            // buttons
            let existing = PathBuf::from(app.dir.trim()).join("showspot.exe").exists();
            let primary_label = if app.running {
                "INSTALLING..."
            } else if app.installed {
                "LAUNCH SHOWSPOT"
            } else if existing {
                "UPDATE"
            } else {
                "INSTALL"
            };
            let install_rect = Rect::from_min_size(origin + Vec2::new(404.0, 354.0), Vec2::new(252.0, 56.0));
            if button(ui, &painter, install_rect, primary_label, "ss-heading", 24.0, true, !app.running) {
                if app.installed {
                    let exe = PathBuf::from(app.dir.trim()).join("showspot.exe");
                    let _ = Command::new(exe).spawn();
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                } else {
                    app.start(ctx);
                }
            }
            let close_rect = Rect::from_min_size(origin + Vec2::new(24.0, 360.0), Vec2::new(110.0, 44.0));
            if button(ui, &painter, close_rect, "CLOSE", "ss-medium", 16.0, false, true) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }

            // log area (last lines)
            let total = app.logs.len();
            let start = total.saturating_sub(6);
            let mut y = 428.0;
            for line in &app.logs[start..] {
                let color = if line.starts_with("Error") {
                    Color32::from_rgb(255, 175, 150)
                } else {
                    dim
                };
                painter.text(
                    origin + Vec2::new(28.0, y),
                    Align2::LEFT_TOP,
                    line,
                    FontId::new(13.5, fam("ss-body")),
                    color,
                );
                y += 18.0;
            }
        });
}

fn main() -> eframe::Result<()> {
    let args = parse_args();

    if args.silent {
        let plan = Plan {
            dir: args.dir.clone().map(PathBuf::from).unwrap_or_else(default_dir),
            desktop: args.desktop,
            startup: args.startup,
            launch: args.launch,
        };
        let mut lines: Vec<String> = Vec::new();
        let result = run_install(&plan, |line| lines.push(line));
        lines.push(match &result {
            Ok(()) => "RESULT: OK".to_string(),
            Err(err) => format!("RESULT: FAILED: {err}"),
        });
        let text = lines.join("\r\n") + "\r\n";
        if let Some(log) = &args.log {
            let _ = std::fs::write(log, &text);
        }
        std::process::exit(if result.is_ok() { 0 } else { 1 });
    }

    let icon = egui::IconData {
        rgba: include_bytes!("../../assets/icon/icon_256.rgba").to_vec(),
        width: 256,
        height: 256,
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Showspot Setup")
            .with_icon(icon)
            .with_inner_size([680.0, 560.0])
            .with_resizable(false),
        ..Default::default()
    };
    eframe::run_native(
        "Showspot Setup",
        options,
        Box::new(move |cc| Ok(Box::new(SetupApp::new(cc, args)))),
    )
}
