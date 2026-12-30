use eframe::egui::Color32;

/// A Showspot colour theme: gradient endpoints, pie/QR accents.
/// Text colour is derived from the gradient (white or black, whichever is more visible).
#[derive(Clone, Copy)]
pub struct Theme {
    pub id: &'static str,
    pub name: &'static str,
    pub bg_top: [u8; 3],
    pub bg_bottom: [u8; 3],
    pub accent: [[u8; 3]; 5],
    pub qr: [u8; 3],
}

/// The 1000x562 design-space the layout from the concept art is authored in.
pub const DESIGN_W: f32 = 1000.0;
pub const DESIGN_H: f32 = 562.0;

pub const THEMES: &[Theme] = &[
    Theme {
        id: "sunset",
        name: "Sunset",
        bg_top: [247, 210, 110],
        bg_bottom: [239, 106, 75],
        accent: [[245, 166, 35], [241, 102, 60], [217, 69, 47], [179, 58, 58], [140, 47, 57]],
        qr: [196, 62, 40],
    },
    Theme {
        id: "lagoon",
        name: "Lagoon",
        bg_top: [63, 208, 224],
        bg_bottom: [29, 95, 168],
        accent: [[127, 227, 240], [44, 143, 214], [27, 79, 146], [14, 47, 92], [82, 182, 201]],
        qr: [27, 79, 146],
    },
    Theme {
        id: "sakura",
        name: "Sakura",
        bg_top: [255, 209, 232],
        bg_bottom: [240, 98, 146],
        accent: [[244, 143, 177], [236, 64, 122], [173, 20, 87], [142, 36, 170], [255, 128, 171]],
        qr: [173, 20, 87],
    },
    Theme {
        id: "citrus",
        name: "Citrus",
        bg_top: [253, 253, 150],
        bg_bottom: [242, 153, 74],
        accent: [[230, 126, 34], [211, 84, 0], [241, 196, 15], [231, 76, 60], [142, 68, 173]],
        qr: [211, 84, 0],
    },
    Theme {
        id: "midnight",
        name: "Midnight",
        bg_top: [43, 45, 94],
        bg_bottom: [16, 18, 35],
        accent: [[124, 131, 253], [92, 107, 192], [63, 81, 181], [159, 168, 218], [38, 198, 218]],
        qr: [52, 58, 120],
    },
    Theme {
        id: "meadow",
        name: "Meadow",
        bg_top: [198, 246, 141],
        bg_bottom: [61, 163, 93],
        accent: [[106, 200, 122], [61, 163, 93], [35, 122, 74], [20, 84, 56], [162, 217, 120]],
        qr: [35, 122, 74],
    },
    Theme {
        id: "graphite",
        name: "Graphite",
        bg_top: [232, 232, 236],
        bg_bottom: [154, 154, 166],
        accent: [[48, 52, 63], [78, 85, 102], [108, 117, 137], [154, 163, 181], [39, 43, 53]],
        qr: [39, 43, 55],
    },
];

pub fn lerp_rgb(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    let t = t.clamp(0.0, 1.0);
    [
        (a[0] as f32 + (b[0] as f32 - a[0] as f32) * t).round() as u8,
        (a[1] as f32 + (b[1] as f32 - a[1] as f32) * t).round() as u8,
        (a[2] as f32 + (b[2] as f32 - a[2] as f32) * t).round() as u8,
    ]
}

pub fn rel_luminance(c: [u8; 3]) -> f32 {
    fn ch(v: u8) -> f32 {
        let s = v as f32 / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    }
    0.2126 * ch(c[0]) + 0.7152 * ch(c[1]) + 0.0722 * ch(c[2])
}

impl Theme {
    pub fn mid(&self) -> [u8; 3] {
        lerp_rgb(self.bg_top, self.bg_bottom, 0.5)
    }

    pub fn text_is_dark(&self) -> bool {
        rel_luminance(self.mid()) > 0.5
    }

    /// White on dark gradients, near-black on bright ones.
    pub fn text_color(&self) -> Color32 {
        if self.text_is_dark() {
            Color32::from_rgb(20, 20, 24)
        } else {
            Color32::from_rgb(255, 255, 255)
        }
    }

    pub fn text_with_alpha(&self, alpha: u8) -> Color32 {
        let c = self.text_color();
        Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)
    }

    /// Panel separators: black on bright gradients, soft white on dark ones.
    pub fn divider(&self) -> Color32 {
        if rel_luminance(self.mid()) < 0.18 {
            Color32::from_rgba_unmultiplied(255, 255, 255, 110)
        } else {
            Color32::from_rgba_unmultiplied(0, 0, 0, 205)
        }
    }

    /// Translucent "glass" card that holds the QR code.
    pub fn card(&self) -> Color32 {
        if self.text_is_dark() {
            Color32::from_rgba_unmultiplied(255, 255, 255, 150)
        } else {
            Color32::from_rgba_unmultiplied(236, 238, 245, 235)
        }
    }

    pub fn card_border(&self) -> Color32 {
        if self.text_is_dark() {
            Color32::from_rgba_unmultiplied(255, 255, 255, 220)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 235)
        }
    }

    pub fn qr_color(&self) -> Color32 {
        Color32::from_rgb(self.qr[0], self.qr[1], self.qr[2])
    }
}
