use eframe::egui::{vec2, Color32, CornerRadius, Painter, Rect, Stroke, StrokeKind, Vec2};

/// A generated QR matrix (true = dark module). Built from the WIFI: payload that
/// `hotspot.ps1` produces.
pub struct QrMatrix {
    pub size: usize,
    pub dark: Vec<bool>,
}

pub fn build(payload: &str) -> Option<QrMatrix> {
    if payload.trim().is_empty() {
        return None;
    }
    let code = qrcode::QrCode::with_error_correction_level(payload.as_bytes(), qrcode::EcLevel::M).ok()?;
    let size = code.width();
    let mut dark = vec![false; size * size];
    for y in 0..size {
        for x in 0..size {
            dark[y * size + x] = code[(x, y)] == qrcode::Color::Dark;
        }
    }
    Some(QrMatrix { size, dark })
}

fn corner(px: f32) -> CornerRadius {
    CornerRadius::same(px.round().clamp(0.0, 255.0) as u8)
}

/// Stylised QR: transparent background, rounded dots, finder patterns as
/// rounded rings with a rounded centre block. Everything is tinted `fill`,
/// which is derived from the active theme.
pub fn draw(painter: &Painter, rect: Rect, m: &QrMatrix, fill: Color32) {
    let n = m.size as f32;
    let cell = rect.width() / n;

    let in_finder = |x: usize, y: usize| -> bool {
        (x < 7 && y < 7) || (x >= m.size - 7 && y < 7) || (x < 7 && y >= m.size - 7)
    };

    // Finder patterns: 7x7 rounded rings with a 3x3 rounded centre.
    for (fx, fy) in [(0usize, 0usize), (m.size - 7, 0), (0, m.size - 7)] {
        let outer = Rect::from_min_size(
            rect.min + vec2(fx as f32 * cell, fy as f32 * cell),
            Vec2::splat(cell * 7.0),
        );
        painter.rect_stroke(
            outer,
            corner(cell * 1.7),
            Stroke::new(cell * 0.95, fill),
            StrokeKind::Inside,
        );
        let inner = Rect::from_min_size(
            outer.min + vec2(cell * 2.0, cell * 2.0),
            Vec2::splat(cell * 3.0),
        );
        painter.rect_filled(inner, corner(cell * 0.9), fill);
    }

    // Data modules as rounded dots.
    let dot_r = cell * 0.44;
    for y in 0..m.size {
        for x in 0..m.size {
            if !m.dark[y * m.size + x] || in_finder(x, y) {
                continue;
            }
            let c = rect.min + vec2((x as f32 + 0.5) * cell, (y as f32 + 0.5) * cell);
            painter.circle_filled(c, dot_r, fill);
        }
    }
}
