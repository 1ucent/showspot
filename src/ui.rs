use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontFamily, FontId, Painter, Pos2, Rect, Sense, Stroke,
    StrokeKind, Ui, Vec2,
};

use crate::app::{ShowspotApp, MAX_PEERS_BUMPED, MAX_PEERS_STANDARD};
use crate::fonts;
use crate::model::Snapshot;
use crate::qr;
use crate::theme::{Theme, DESIGN_H, DESIGN_W};

const DIV1_X: f32 = 327.0;
const DIV2_X: f32 = 715.0;
const MID_SPLIT_Y: f32 = 305.0;

/// Maps the 1000x562 design-space coordinates from the concept art onto the
/// real screen, letterboxed and centred.
pub struct Space {
    pub ox: f32,
    pub oy: f32,
    pub s: f32,
}

impl Space {
    fn new(screen: Rect) -> Self {
        let s = (screen.width() / DESIGN_W)
            .min(screen.height() / DESIGN_H)
            .max(0.01);
        let ox = screen.left() + (screen.width() - DESIGN_W * s) * 0.5;
        let oy = screen.top() + (screen.height() - DESIGN_H * s) * 0.5;
        Self { ox, oy, s }
    }

    pub fn p(&self, x: f32, y: f32) -> Pos2 {
        Pos2::new(self.ox + x * self.s, self.oy + y * self.s)
    }

    pub fn r(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(self.p(x, y), Vec2::new(w * self.s, h * self.s))
    }
}

pub fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

fn fam(name: &str) -> FontFamily {
    FontFamily::Name(name.to_owned().into())
}

fn font(name: &str, px: f32) -> FontId {
    FontId::new(px.max(1.0), fam(name))
}
pub struct Canvas<'a> {
    pub painter: &'a Painter,
    pub sp: &'a Space,
}

impl<'a> Canvas<'a> {
    pub fn text(
        &self,
        x: f32,
        y: f32,
        anchor: Align2,
        value: &str,
        family: &str,
        size: f32,
        color: Color32,
    ) -> Rect {
        self.painter.text(
            self.sp.p(x, y),
            anchor,
            value,
            font(family, size * self.sp.s),
            color,
        )
    }

    pub fn width(&self, value: &str, family: &str, size: f32) -> f32 {
        let galley = self.painter.layout_no_wrap(
            value.to_owned(),
            font(family, size * self.sp.s),
            Color32::WHITE,
        );
        galley.size().x / self.sp.s
    }

    /// Largest font size (<= max_size) that keeps `value` inside max_width.
    pub fn fit(&self, value: &str, family: &str, max_size: f32, min_size: f32, max_width: f32) -> f32 {
        let mut size = max_size;
        while size > min_size && self.width(value, family, size) > max_width {
            size -= 0.5;
        }
        size
    }

    pub fn rect(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        self.sp.r(x, y, w, h)
    }

    pub fn corner(&self, radius: f32) -> CornerRadius {
        CornerRadius::same((radius * self.sp.s).round().clamp(0.0, 255.0) as u8)
    }

    pub fn fill_round(&self, rect: Rect, radius: f32, color: Color32) {
        self.painter.rect_filled(rect, self.corner(radius), color);
    }

    pub fn stroke_round(&self, rect: Rect, radius: f32, width: f32, color: Color32) {
        self.painter.rect_stroke(
            rect,
            self.corner(radius),
            Stroke::new(width * self.sp.s, color),
            StrokeKind::Inside,
        );
    }

    pub fn hline(&self, x1: f32, x2: f32, y: f32, width: f32, color: Color32) {
        self.painter.line_segment(
            [self.sp.p(x1, y), self.sp.p(x2, y)],
            Stroke::new(width * self.sp.s, color),
        );
    }

    pub fn vline(&self, x: f32, y1: f32, y2: f32, width: f32, color: Color32) {
        self.painter.line_segment(
            [self.sp.p(x, y1), self.sp.p(x, y2)],
            Stroke::new(width * self.sp.s, color),
        );
    }
    pub fn wrap(&self, value: &str, family: &str, size: f32, max_width: f32) -> Vec<String> {
        let mut lines: Vec<String> = Vec::new();
        for paragraph in value.split('\n') {
            let mut current = String::new();
            for word in paragraph.split_whitespace() {
                let candidate = if current.is_empty() {
                    word.to_string()
                } else {
                    format!("{current} {word}")
                };
                if current.is_empty() || self.width(&candidate, family, size) <= max_width {
                    current = candidate;
                } else {
                    lines.push(std::mem::take(&mut current));
                    current = word.to_string();
                }
            }
            lines.push(current);
        }
        lines
    }

    /// Paints wrapped text, returns the y just below the last line.
    #[allow(clippy::too_many_arguments)]
    pub fn paragraph(
        &self,
        x: f32,
        y: f32,
        value: &str,
        family: &str,
        size: f32,
        line_height: f32,
        max_width: f32,
        color: Color32,
    ) -> f32 {
        let mut cursor = y;
        for line in self.wrap(value, family, size, max_width) {
            self.text(x, cursor, Align2::LEFT_TOP, &line, family, size, color);
            cursor += line_height;
        }
        cursor
    }
}

pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0usize;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{:.0} {}", value, UNITS[unit])
    } else {
        format!("{:.1} {}", value, UNITS[unit])
    }
}

pub fn format_uptime(seconds: u64) -> String {
    let days = seconds / 86_400;
    let hours = (seconds % 86_400) / 3_600;
    let minutes = (seconds % 3_600) / 60;
    if days > 0 {
        format!("{days}d {hours}h")
    } else if hours > 0 {
        format!("{hours}h {minutes}m")
    } else {
        format!("{minutes}m")
    }
}

/// Full-bleed top-to-bottom gradient (thin bands: cheap and crisp).
fn gradient(painter: &Painter, rect: Rect, top: [u8; 3], bottom: [u8; 3]) {
    let bands = 160;
    for i in 0..bands {
        let t = i as f32 / (bands - 1) as f32;
        let y0 = rect.top() + rect.height() * (i as f32 / bands as f32);
        let y1 = rect.top() + rect.height() * ((i + 1) as f32 / bands as f32);
        let color = rgb(crate::theme::lerp_rgb(top, bottom, t));
        painter.rect_filled(
            Rect::from_min_max(Pos2::new(rect.left(), y0), Pos2::new(rect.right(), y1 + 1.0)),
            0.0,
            color,
        );
    }
}

/// Pie chart as a triangle-fan mesh: works for any slice size (including a
/// single 100% slice, which a convex polygon cannot represent) and blends
/// cleanly with translucent themes.
fn pie(painter: &Painter, center: Pos2, radius: f32, slices: &[(f32, Color32)]) {
    let mut mesh = egui::Mesh::default();
    let mut start = -std::f32::consts::FRAC_PI_2;
    for (share, color) in slices {
        let sweep = (share * std::f32::consts::TAU).clamp(0.0, std::f32::consts::TAU);
        if sweep < 0.001 {
            continue;
        }
        let steps = ((sweep * 22.0).ceil() as usize).max(3);
        let center_idx = mesh.vertices.len() as u32;
        mesh.colored_vertex(center, *color);
        let rim_start = center_idx + 1;
        for i in 0..=steps {
            let angle = start + sweep * (i as f32 / steps as f32);
            let point = center + Vec2::new(angle.cos(), angle.sin()) * radius;
            mesh.colored_vertex(point, *color);
        }
        for i in 0..steps as u32 {
            mesh.add_triangle(center_idx, rim_start + i, rim_start + i + 1);
        }
        start += sweep;
    }
    painter.add(egui::Shape::Mesh(mesh.into()));
}
/// Clickable, underlined "Click here for settings" label.
#[allow(clippy::too_many_arguments)]
fn settings_link(
    app: &mut ShowspotApp,
    ui: &Ui,
    cv: &Canvas,
    x: f32,
    y: f32,
    anchor: Align2,
    size: f32,
    color: Color32,
    id: &str,
) {
    let rect = cv.text(x, y, anchor, "Click here for settings", fonts::BODY_MEDIUM, size, color);
    let hit = ui.interact(
        rect.expand2(Vec2::new(8.0, 8.0)),
        ui.make_persistent_id(id),
        Sense::click(),
    );
    if hit.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let underline_y = rect.bottom() + 1.5 * cv.sp.s;
    cv.painter.line_segment(
        [
            Pos2::new(rect.left(), underline_y),
            Pos2::new(rect.right(), underline_y),
        ],
        Stroke::new(1.4 * cv.sp.s, color),
    );
    if hit.clicked() {
        app.open_settings();
    }
}

pub fn draw(app: &mut ShowspotApp, ctx: &egui::Context) {
    let screen = ctx.screen_rect();
    let sp = Space::new(screen);
    let snap = app.snapshot.clone();
    let theme = *app.current_theme();
    let text = theme.text_color();

    egui::CentralPanel::default()
        .frame(egui::Frame::NONE)
        .show(ctx, |ui| {
            let painter = ui.painter().clone();
            gradient(&painter, screen, theme.bg_top, theme.bg_bottom);
            let cv = Canvas {
                painter: &painter,
                sp: &sp,
            };

            if snap.generated_at.is_empty() && app.last_error.is_none() {
                cv.text(500.0, 240.0, Align2::CENTER_CENTER, "SHOWSPOT", fonts::HEADING, 78.0, text);
                cv.text(
                    500.0,
                    316.0,
                    Align2::CENTER_CENTER,
                    "DETECTING HOTSPOT...",
                    fonts::BODY_MEDIUM,
                    16.0,
                    text,
                );
            } else if snap.status.state == "on" {
                draw_dashboard(app, ui, &cv, &painter, &snap, &theme, &sp);
            } else {
                draw_error(app, ui, &cv, &snap, &theme);
            }

            if app.settings_open {
                draw_settings(app, ui, &painter, &sp);
            }

            if let Some(t) = app.intro_progress() {
                draw_intro(&painter, screen, &theme, t);
            }
        });
}
/// Full-screen "WIFI OFF" / error-code screen from the second concept frame.
///   1 = wifi is disabled, ask the owner to enable it
///   2 = failed to initialize network (2)
///   3 = parent wifi network is unavailable (3)
fn draw_error(app: &mut ShowspotApp, ui: &Ui, cv: &Canvas, snap: &Snapshot, theme: &Theme) {
    let text = theme.text_color();
    let (title, fallback) = match snap.status.error_code {
        2 => ("NETWORK ERROR", "FAILED TO INITIALIZE NETWORK (2)"),
        3 => ("WIFI OFF", "PARENT WIFI NETWORK IS UNAVAILABLE (3)"),
        _ => ("WIFI OFF", "WIFI IS DISABLED, ASK THE OWNER TO ENABLE IT!"),
    };
    let subtitle = if snap.status.error_text.is_empty() {
        fallback.to_string()
    } else {
        snap.status.error_text.clone()
    };

    cv.text(500.0, 236.0, Align2::CENTER_CENTER, title, fonts::HEADING, 96.0, text);
    let size = cv.fit(&subtitle, fonts::BODY_MEDIUM, 18.0, 11.0, 780.0);
    cv.text(500.0, 304.0, Align2::CENTER_CENTER, &subtitle, fonts::BODY_MEDIUM, size, text);

    if let Some(err) = &app.last_error {
        let note = format!("collector: {err}");
        let size = cv.fit(&note, fonts::BODY, 11.0, 8.0, 780.0);
        cv.text(500.0, 336.0, Align2::CENTER_CENTER, &note, fonts::BODY, size, theme.text_with_alpha(170));
    }

    settings_link(app, ui, cv, 500.0, 520.0, Align2::CENTER_CENTER, 13.5, text, "error-settings-link");
}
/// The broadcasting dashboard: SSID + QR | connected devices + data stats | more info.
fn draw_dashboard(
    app: &mut ShowspotApp,
    ui: &Ui,
    cv: &Canvas,
    painter: &Painter,
    snap: &Snapshot,
    theme: &Theme,
    sp: &Space,
) {
    let text = theme.text_color();
    let dim = theme.text_with_alpha(190);
    let divider = theme.divider();
    let heading = fonts::HEADING;
    let body = fonts::BODY;
    let medium = fonts::BODY_MEDIUM;

    // panel separators (as in the concept art)
    cv.vline(DIV1_X, 0.0, DESIGN_H, 3.0, divider);
    cv.vline(DIV2_X, 0.0, DESIGN_H, 3.0, divider);
    cv.hline(DIV1_X, DIV2_X, MID_SPLIT_Y, 3.0, divider);

    // ---------- column 1: MY SSID IS: <ssid> + QR code --------------------
    let ssid = if snap.hotspot.ssid.is_empty() {
        "-".to_string()
    } else {
        snap.hotspot.ssid.clone()
    };
    let heading_text = format!("MY SSID IS: {ssid}");
    let size = cv.fit(&heading_text, heading, 40.0, 14.0, 300.0);
    cv.text(16.0, 10.0, Align2::LEFT_TOP, &heading_text, heading, size, text);

    let parent_raw = if snap.status.parent_ssid.is_empty() {
        snap.info.parent_ssid.clone()
    } else {
        snap.status.parent_ssid.clone()
    };
    let parent = if parent_raw.is_empty() {
        "unknown.".to_string()
    } else {
        format!("{parent_raw}.")
    };
    let mut y = 66.0;
    y = cv.paragraph(18.0, y, "This laptop is repeating WIFI from the network", body, 12.5, 15.5, 296.0, dim);
    y = cv.paragraph(18.0, y, &parent, medium, 12.5, 15.5, 296.0, text);
    y += 7.0;
    y = cv.paragraph(18.0, y, "To connect, scan this QR code, or connect to", body, 12.5, 15.5, 296.0, dim);
    let _ = cv.paragraph(18.0, y, &format!("{ssid} in your Wifi settings."), medium, 12.5, 15.5, 296.0, text);

    let card = cv.rect(22.0, 168.0, 253.0, 270.0);
    cv.fill_round(card, 26.0, theme.card());
    cv.stroke_round(card, 26.0, 3.0, theme.card_border());
    match &app.qr {
        Some(matrix) => {
            let target = Rect::from_center_size(card.center(), Vec2::splat(206.0 * sp.s));
            qr::draw(painter, target, matrix, theme.qr_color());
        }
        None => {
            cv.text(148.5, 303.0, Align2::CENTER_CENTER, "NO QR", medium, 16.0, theme.qr_color());
        }
    }

    // ---------- column 2 top: CONNECTED DEVICES ---------------------------
    let title = "CONNECTED DEVICES:";
    let size = cv.fit(title, heading, 40.0, 14.0, 356.0);
    cv.text(DIV1_X + 16.0, 10.0, Align2::LEFT_TOP, title, heading, size, text);
    let clients = &snap.hotspot.clients;
    cv.text(
        DIV1_X + 18.0,
        62.0,
        Align2::LEFT_TOP,
        &format!("Devices connected: {}", clients.len()),
        body,
        13.0,
        dim,
    );
    let mut dy = 88.0;
    if clients.is_empty() {
        cv.text(DIV1_X + 18.0, dy, Align2::LEFT_TOP, "No devices connected", medium, 14.0, dim);
    } else {
        for client in clients.iter().take(6) {
            let name = if client.name.is_empty() { "Device".to_string() } else { client.name.clone() };
            let mac = if client.mac.is_empty() { "unknown".to_string() } else { client.mac.clone() };
            let line = format!("{name} - ({mac})");
            let size = cv.fit(&line, medium, 14.5, 9.0, 352.0);
            cv.text(DIV1_X + 18.0, dy, Align2::LEFT_TOP, &line, medium, size, text);
            dy += 22.0;
        }
        if clients.len() > 6 {
            cv.text(DIV1_X + 18.0, dy, Align2::LEFT_TOP, &format!("+ {} more", clients.len() - 6), body, 13.0, dim);
        }
    }
    // ---------- column 2 bottom: DATA STATISTICS --------------------------
    let size = cv.fit("DATA STATISTICS", heading, 32.0, 14.0, 350.0);
    cv.text(DIV1_X + 16.0, MID_SPLIT_Y + 8.0, Align2::LEFT_TOP, "DATA STATISTICS", heading, size, text);

    let center = sp.p(412.0, 470.0);
    let radius = 66.0 * sp.s;
    let total: u64 = snap.stats.slices.iter().map(|s| s.bytes).sum();
    if total > 0 {
        let parts: Vec<(f32, Color32)> = snap
            .stats
            .slices
            .iter()
            .enumerate()
            .map(|(i, s)| (s.bytes as f32 / total as f32, rgb(theme.accent[i % theme.accent.len()])))
            .collect();
        pie(painter, center, radius, &parts);
    } else {
        painter.circle_filled(center, radius, Color32::from_rgba_unmultiplied(255, 255, 255, 46));
    }

    if snap.stats.slices.is_empty() {
        cv.text(505.0, 462.0, Align2::LEFT_TOP, "No traffic recorded yet", medium, 14.0, dim);
    } else {
        let count = snap.stats.slices.len() as f32;
        let mut ly = 470.0 - count * 11.0 + 1.0;
        for (i, slice) in snap.stats.slices.iter().enumerate() {
            let swatch = cv.rect(505.0, ly + 3.0, 10.0, 10.0);
            cv.fill_round(swatch, 2.5, rgb(theme.accent[i % theme.accent.len()]));
            let label = format!("{} - {}", slice.label, format_bytes(slice.bytes));
            let size = cv.fit(&label, medium, 14.0, 8.5, 196.0);
            cv.text(522.0, ly, Align2::LEFT_TOP, &label, medium, size, text);
            ly += 22.0;
        }
    }

    // all-time totals from the analytics store
    let all_time = format!(
        "All-time: {} - {} session{}",
        format_bytes(snap.stats.lifetime_bytes),
        snap.stats.sessions_count,
        if snap.stats.sessions_count == 1 { "" } else { "s" }
    );
    cv.text(DIV1_X + 18.0, 543.0, Align2::LEFT_TOP, &all_time, body, 12.5, dim);

    // ---------- column 3: MORE INFO ---------------------------------------
    let size = cv.fit("MORE INFO", heading, 40.0, 14.0, 253.0);
    cv.text(DIV2_X + 16.0, 8.0, Align2::LEFT_TOP, "MORE INFO", heading, size, text);

    let info = &snap.info;
    let adapter = if info.adapter_description.is_empty() {
        info.adapter_name.clone()
    } else {
        format!("{} ({})", info.adapter_name, info.adapter_description)
    };
    let password = if info.password.is_empty() {
        snap.hotspot.passphrase.clone()
    } else {
        info.password.clone()
    };
    let max_peers = if info.max_peers > 0 {
        info.max_peers
    } else {
        snap.hotspot.max_clients
    };
    let model = if info.computer_model.is_empty() {
        info.computer_name.clone()
    } else {
        info.computer_model.clone()
    };
    let battery_row = match info.battery_percent {
        Some(p) if p >= 0 => {
            if info.battery_charging {
                format!("Battery: {p}% (charging)")
            } else {
                format!("Battery: {p}%")
            }
        }
        _ => String::new(),
    };
    let rows = [
        format!("Adapter: {adapter}"),
        format!("Uptime: {}", format_uptime(info.uptime_seconds)),
        battery_row,
        format!("Model: {model}"),
        format!("Password: {password}"),
        format!("Max peers: {max_peers}"),
    ];
    let mut iy = 60.0;
    for row in rows {
        if row.is_empty() || row.trim_end().ends_with(':') {
            continue;
        }
        iy = cv.paragraph(DIV2_X + 16.0, iy, &row, body, 13.5, 16.5, 250.0, text);
        iy += 5.0;
    }
    settings_link(app, ui, cv, DIV2_X + 16.0, iy + 6.0, Align2::LEFT_TOP, 14.0, text, "info-settings-link");
}
/// Settings overlay: theme switcher, hotspot name/password, max connected
/// devices (registry) and the hotspot on/off switch.
fn draw_settings(app: &mut ShowspotApp, ui: &mut Ui, painter: &Painter, sp: &Space) {
    let cv = Canvas { painter, sp };
    let white = Color32::from_rgb(245, 245, 250);
    let dim = Color32::from_rgba_unmultiplied(245, 245, 250, 150);
    let heading = fonts::HEADING;
    let medium = fonts::BODY_MEDIUM;

    painter.rect_filled(ui.max_rect(), 0.0, Color32::from_rgba_unmultiplied(0, 0, 0, 175));
    let panel = cv.rect(170.0, 40.0, 660.0, 486.0);
    cv.fill_round(panel, 22.0, Color32::from_rgba_unmultiplied(18, 18, 24, 248));
    cv.stroke_round(panel, 22.0, 1.5, Color32::from_rgba_unmultiplied(255, 255, 255, 36));

    cv.text(196.0, 56.0, Align2::LEFT_TOP, "SETTINGS", heading, 34.0, white);

    // close button
    let close_rect = cv.rect(780.0, 60.0, 32.0, 32.0);
    let close_hit = ui.interact(close_rect, ui.make_persistent_id("showspot-close"), Sense::click());
    cv.fill_round(
        close_rect,
        8.0,
        if close_hit.hovered() {
            Color32::from_rgba_unmultiplied(255, 255, 255, 46)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 18)
        },
    );
    cv.text(796.0, 76.0, Align2::CENTER_CENTER, "X", medium, 15.0, white);
    if close_hit.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if close_hit.clicked() {
        app.settings_open = false;
    }

    // ---------- theme switcher -------------------------------------------
    cv.text(196.0, 108.0, Align2::LEFT_TOP, "THEME", medium, 12.5, dim);
    for (i, t) in crate::theme::THEMES.iter().enumerate() {
        let rx = 196.0 + (i % 4) as f32 * 150.0;
        let ry = 126.0 + (i / 4) as f32 * 50.0;
        let rect = cv.rect(rx, ry, 140.0, 42.0);
        let hit = ui.interact(rect, ui.make_persistent_id(("showspot-theme", i)), Sense::click());
        cv.fill_round(rect, 10.0, rgb(t.mid()));
        if i == app.theme_index {
            cv.stroke_round(rect, 10.0, 2.5, Color32::WHITE);
        } else if hit.hovered() {
            cv.stroke_round(rect, 10.0, 1.5, Color32::from_rgba_unmultiplied(255, 255, 255, 150));
        }
        for (k, c) in [t.bg_top, t.bg_bottom, t.accent[0], t.qr].iter().enumerate() {
            let center = sp.p(rx + 17.0 + k as f32 * 13.0, ry + 21.0);
            painter.circle_filled(center, 5.0 * sp.s, rgb(*c));
            painter.circle_stroke(
                center,
                5.0 * sp.s,
                Stroke::new(1.0 * sp.s, Color32::from_rgba_unmultiplied(0, 0, 0, 70)),
            );
        }
        let name_size = cv.fit(t.name, medium, 12.5, 8.0, 66.0);
        cv.text(rx + 70.0, ry + 21.0, Align2::LEFT_CENTER, t.name, medium, name_size, t.text_color());
        if hit.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if hit.clicked() {
            app.set_theme(i);
        }
    }

    // ---------- SSID + password inputs -----------------------------------
    cv.text(196.0, 238.0, Align2::LEFT_TOP, "HOTSPOT NAME (SSID)", medium, 12.5, dim);
    let ssid_rect = cv.rect(196.0, 256.0, 290.0, 32.0);
    cv.fill_round(ssid_rect, 8.0, Color32::from_rgba_unmultiplied(255, 255, 255, 20));
    let _ = ui.put(
        ssid_rect.shrink2(Vec2::new(9.0 * sp.s, 5.0 * sp.s)),
        egui::TextEdit::singleline(&mut app.edit_ssid)
            .font(FontId::new(15.0 * sp.s, fam(medium)))
            .text_color(white)
            .frame(false)
            .char_limit(32)
            .desired_width(f32::INFINITY),
    );

    cv.text(506.0, 238.0, Align2::LEFT_TOP, "PASSWORD", medium, 12.5, dim);
    let pass_rect = cv.rect(506.0, 256.0, 308.0, 32.0);
    cv.fill_round(pass_rect, 8.0, Color32::from_rgba_unmultiplied(255, 255, 255, 20));
    let _ = ui.put(
        pass_rect.shrink2(Vec2::new(9.0 * sp.s, 5.0 * sp.s)),
        egui::TextEdit::singleline(&mut app.edit_password)
            .font(FontId::new(15.0 * sp.s, fam(medium)))
            .text_color(white)
            .frame(false)
            .char_limit(63)
            .desired_width(f32::INFINITY),
    );
    // ---------- max connected devices (registry: WifiMaxPeers) -----------
    cv.text(196.0, 304.0, Align2::LEFT_TOP, "MAX CONNECTED DEVICES", medium, 12.5, dim);
    cv.text(
        452.0,
        305.0,
        Align2::LEFT_TOP,
        "(registry: WifiMaxPeers, 1-8, bump it up = 12)",
        medium,
        11.0,
        dim,
    );

    let minus_rect = cv.rect(196.0, 322.0, 30.0, 30.0);
    let minus_hit = ui.interact(minus_rect, ui.make_persistent_id("showspot-max-minus"), Sense::click());
    cv.fill_round(
        minus_rect,
        8.0,
        if minus_hit.hovered() {
            Color32::from_rgba_unmultiplied(255, 255, 255, 46)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 20)
        },
    );
    cv.text(211.0, 337.0, Align2::CENTER_CENTER, "-", medium, 18.0, white);
    cv.text(241.0, 337.0, Align2::CENTER_CENTER, &app.edit_max.to_string(), medium, 17.0, white);
    let plus_rect = cv.rect(256.0, 322.0, 30.0, 30.0);
    let plus_hit = ui.interact(plus_rect, ui.make_persistent_id("showspot-max-plus"), Sense::click());
    cv.fill_round(
        plus_rect,
        8.0,
        if plus_hit.hovered() {
            Color32::from_rgba_unmultiplied(255, 255, 255, 46)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 20)
        },
    );
    cv.text(271.0, 337.0, Align2::CENTER_CENTER, "+", medium, 18.0, white);
    if minus_hit.clicked() && app.edit_max > 1 {
        app.edit_max -= 1;
    }
    if plus_hit.clicked() && app.edit_max < MAX_PEERS_BUMPED {
        app.edit_max += 1;
    }

    // "Bump it up" mode: push the registry limit past Windows' usual 8 to 12.
    let bumped = app.edit_max > MAX_PEERS_STANDARD;
    let bump_rect = cv.rect(300.0, 322.0, 150.0, 30.0);
    let bump_hit = ui.interact(bump_rect, ui.make_persistent_id("showspot-bump"), Sense::click());
    let bump_fill = if bumped {
        if bump_hit.hovered() {
            Color32::from_rgb(235, 235, 242)
        } else {
            Color32::from_rgb(250, 250, 253)
        }
    } else if bump_hit.hovered() {
        Color32::from_rgba_unmultiplied(255, 255, 255, 52)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 22)
    };
    cv.fill_round(bump_rect, 8.0, bump_fill);
    if bumped {
        cv.stroke_round(bump_rect, 8.0, 1.5, white);
    }
    let bump_label = if bumped { "BUMPED TO 12" } else { "BUMP IT UP" };
    let bump_color = if bumped { Color32::from_rgb(20, 20, 24) } else { white };
    let bump_size = cv.fit(bump_label, medium, 13.0, 9.0, 136.0);
    cv.text(375.0, 337.0, Align2::CENTER_CENTER, bump_label, medium, bump_size, bump_color);
    if bump_hit.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if bump_hit.clicked() {
        app.edit_max = if bumped {
            MAX_PEERS_STANDARD
        } else {
            MAX_PEERS_BUMPED
        };
    }

    // ---------- hotspot on/off + apply -------------------------------------
    let is_on = app.snapshot.status.state == "on";
    let toggle_rect = cv.rect(196.0, 372.0, 230.0, 38.0);
    let toggle_hit = ui.interact(toggle_rect, ui.make_persistent_id("showspot-toggle"), Sense::click());
    cv.fill_round(
        toggle_rect,
        10.0,
        if toggle_hit.hovered() {
            Color32::from_rgba_unmultiplied(255, 255, 255, 60)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 26)
        },
    );
    let toggle_label = if is_on { "TURN HOTSPOT OFF" } else { "TURN HOTSPOT ON" };
    cv.text(311.0, 391.0, Align2::CENTER_CENTER, toggle_label, medium, 14.0, white);
    if toggle_hit.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if toggle_hit.clicked() && !app.applying {
        app.start_apply(vec![crate::app::Action::SetEnabled(
            if is_on { "off".to_string() } else { "on".to_string() },
        )]);
    }
    let state_text = if is_on { "Status: broadcasting" } else { "Status: off" };
    cv.text(440.0, 391.0, Align2::LEFT_CENTER, state_text, medium, 12.5, dim);

    let apply_rect = cv.rect(600.0, 372.0, 130.0, 38.0);
    let apply_hit = ui.interact(apply_rect, ui.make_persistent_id("showspot-apply"), Sense::click());
    let apply_enabled = !app.applying;
    let apply_fill = if !apply_enabled {
        Color32::from_rgba_unmultiplied(255, 255, 255, 20)
    } else if apply_hit.hovered() {
        Color32::from_rgba_unmultiplied(255, 255, 255, 80)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 44)
    };
    cv.fill_round(apply_rect, 10.0, apply_fill);
    let apply_label = if app.applying { "APPLYING..." } else { "APPLY" };
    let apply_size = cv.fit(apply_label, medium, 14.5, 9.0, 116.0);
    cv.text(665.0, 391.0, Align2::CENTER_CENTER, apply_label, medium, apply_size, white);
    if apply_enabled {
        if apply_hit.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if apply_hit.clicked() {
            app.apply_edits();
        }
    }

    // ---------- status message --------------------------------------------
    if let Some((ok, message)) = &app.apply_message {
        let color = if *ok {
            Color32::from_rgb(150, 235, 170)
        } else {
            Color32::from_rgb(255, 150, 140)
        };
        let _ = cv.paragraph(196.0, 422.0, message, medium, 12.5, 15.0, 620.0, color);
    }

    // ---------- ultra mode + elevation --------------------------------------
    let ultra_active = app.snapshot.status.ultra_active;
    let armed = app.ultra_armed;
    let ultra_rect = cv.rect(196.0, 470.0, 230.0, 36.0);
    let ultra_hit = ui.interact(ultra_rect, ui.make_persistent_id("showspot-ultra"), Sense::click());
    let u_fill = if ultra_active || armed {
        if ultra_hit.hovered() {
            Color32::from_rgb(228, 228, 238)
        } else {
            Color32::from_rgb(250, 250, 253)
        }
    } else if ultra_hit.hovered() {
        Color32::from_rgba_unmultiplied(255, 255, 255, 56)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 24)
    };
    let u_text = if ultra_active || armed {
        Color32::from_rgb(20, 20, 24)
    } else {
        white
    };
    cv.fill_round(ultra_rect, 10.0, u_fill);
    let ultra_label = if ultra_active {
        "LEAVE ULTRA MODE"
    } else if armed {
        "CONFIRM: CLOSE EVERYTHING"
    } else {
        "ULTRA MODE"
    };
    let u_size = cv.fit(ultra_label, medium, 13.0, 8.5, 214.0);
    cv.text(311.0, 488.0, Align2::CENTER_CENTER, ultra_label, medium, u_size, u_text);
    if ultra_hit.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if ultra_hit.clicked() && !app.applying {
        if ultra_active {
            app.ultra_armed = false;
            app.start_apply(vec![crate::app::Action::SetUltra("off".to_string())]);
        } else if armed {
            app.ultra_armed = false;
            app.start_apply(vec![crate::app::Action::SetUltra("on".to_string())]);
        } else {
            app.ultra_armed = true;
            app.ultra_armed_at = Some(std::time::Instant::now());
        }
    }

    if !app.snapshot.status.elevated {
        let rel_rect = cv.rect(440.0, 470.0, 180.0, 36.0);
        let rel_hit = ui.interact(rel_rect, ui.make_persistent_id("showspot-elevate"), Sense::click());
        cv.fill_round(
            rel_rect,
            10.0,
            if rel_hit.hovered() {
                Color32::from_rgba_unmultiplied(255, 255, 255, 46)
            } else {
                Color32::from_rgba_unmultiplied(255, 255, 255, 20)
            },
        );
        cv.text(530.0, 488.0, Align2::CENTER_CENTER, "RELAUNCH AS ADMIN", medium, 12.0, white);
        if rel_hit.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if rel_hit.clicked() && crate::scripts::relaunch_elevated() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    let hint = if ultra_active {
        "Ultra mode is ON - only Showspot is running. Leave it to restore apps, services and explorer."
    } else if armed {
        "Confirm: closes every other app, stops heavy services, turns off visual effects. Hotspot stays up."
    } else if !app.snapshot.status.elevated {
        "Run as administrator to change the device limit (WifiMaxPeers) and to use ultra mode."
    } else {
        "Ultra mode closes every other app, stops heavy services and disables visual effects."
    };
    cv.text(196.0, 512.0, Align2::LEFT_TOP, hint, medium, 10.5, dim);
}

/// First-start animation: the SHOWSPOT wordmark rises in over the gradient,
/// then the overlay fades away to reveal the dashboard. `t` runs 0..1.
fn draw_intro(painter: &Painter, rect: Rect, theme: &Theme, t: f32) {
    let ease_out = |x: f32| 1.0 - (1.0 - x.clamp(0.0, 1.0)).powi(3);
    let overlay_a = if t < 0.70 {
        1.0
    } else {
        ((1.0 - t) / 0.30).clamp(0.0, 1.0)
    };
    let bands = 48;
    for i in 0..bands {
        let bt = i as f32 / (bands - 1) as f32;
        let y0 = rect.top() + rect.height() * (i as f32 / bands as f32);
        let y1 = rect.top() + rect.height() * ((i + 1) as f32 / bands as f32);
        let c = crate::theme::lerp_rgb(theme.bg_top, theme.bg_bottom, bt);
        let color = Color32::from_rgba_unmultiplied(c[0], c[1], c[2], (255.0 * overlay_a).round() as u8);
        painter.rect_filled(
            Rect::from_min_max(Pos2::new(rect.left(), y0), Pos2::new(rect.right(), y1 + 1.0)),
            0.0,
            color,
        );
    }

    let sp = Space::new(rect);
    let cv = Canvas { painter, sp: &sp };
    let enter = ease_out((t / 0.42).clamp(0.0, 1.0));
    let rise = (1.0 - enter) * 44.0;
    let logo_size = 120.0 * (0.93 + 0.07 * enter);
    let logo_alpha = (255.0 * overlay_a).round() as u8;
    cv.text(
        500.0,
        250.0 + rise,
        Align2::CENTER_CENTER,
        "SHOWSPOT",
        fonts::HEADING,
        logo_size,
        theme.text_with_alpha(logo_alpha),
    );

    let sweep = ease_out(((t - 0.10) / 0.45).clamp(0.0, 1.0));
    if sweep > 0.01 {
        let half = 150.0 * sweep;
        cv.hline(
            500.0 - half,
            500.0 + half,
            308.0 + rise * 0.4,
            2.0,
            theme.text_with_alpha((210.0 * overlay_a).round() as u8),
        );
    }

    let sub_t = ((t - 0.16) / 0.26).clamp(0.0, 1.0);
    if sub_t > 0.0 {
        let sub_color = theme.text_with_alpha((225.0 * sub_t * overlay_a).round() as u8);
        cv.text(
            500.0,
            336.0 + rise,
            Align2::CENTER_CENTER,
            "HOTSPOT DASHBOARD",
            fonts::BODY_MEDIUM,
            16.0,
            sub_color,
        );
    }
}
