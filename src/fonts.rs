use std::path::Path;
use std::sync::Arc;

use eframe::egui::{FontData, FontDefinitions, FontFamily};

use crate::scripts;

/// Custom family names. The heading slot is meant for Abolition, the body slot
/// for Carlmax: drop `abolition.otf/ttf` and `carlmax.ttf` into `assets/fonts`
/// and they take priority over the bundled Anton / Barlow Condensed lookalikes.
pub const HEADING: &str = "showspot-heading";
pub const BODY: &str = "showspot-body";
pub const BODY_MEDIUM: &str = "showspot-body-medium";

fn read_file(dir: &Path, name: &str) -> Option<Vec<u8>> {
    std::fs::read(dir.join(name)).ok()
}

/// First `prefix*.ttf|otf` (case-insensitive) in the fonts folder.
fn find_preferred(dir: &Path, prefix: &str) -> Option<Vec<u8>> {
    let entries = std::fs::read_dir(dir).ok()?;
    let mut candidates: Vec<(String, std::path::PathBuf)> = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if name.starts_with(prefix) && (name.ends_with(".ttf") || name.ends_with(".otf")) {
            candidates.push((name, entry.path()));
        }
    }
    candidates.sort_by(|a, b| a.0.cmp(&b.0));
    for (_, path) in candidates {
        if let Ok(bytes) = std::fs::read(&path) {
            return Some(bytes);
        }
    }
    None
}

fn register(
    fonts: &mut FontDefinitions,
    key: &str,
    family_name: &str,
    bytes: Vec<u8>,
    fallback: &[String],
) {
    fonts
        .font_data
        .insert(key.to_string(), Arc::new(FontData::from_owned(bytes)));
    let mut chain = vec![key.to_string()];
    chain.extend(fallback.iter().cloned());
    fonts
        .families
        .insert(FontFamily::Name(family_name.into()), chain);
}

pub fn install(ctx: &eframe::egui::Context) {
    let dir = scripts::assets_dir().join("fonts");

    let heading = find_preferred(&dir, "abolition").or_else(|| read_file(&dir, "Anton-Regular.ttf"));
    let body = find_preferred(&dir, "carlmax").or_else(|| read_file(&dir, "BarlowCondensed-Regular.ttf"));
    let body_medium = find_preferred(&dir, "carlmax")
        .or_else(|| read_file(&dir, "BarlowCondensed-Medium.ttf"))
        .or_else(|| body.clone());

    let mut fonts = FontDefinitions::default();
    let fallback: Vec<String> = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    match heading {
        Some(bytes) => register(&mut fonts, "showspot-heading", HEADING, bytes, &fallback),
        None => {
            fonts
                .families
                .insert(FontFamily::Name(HEADING.into()), fallback.clone());
        }
    }

    match body.clone() {
        Some(bytes) => {
            register(&mut fonts, "showspot-body", BODY, bytes, &fallback);
            // Default widgets (text fields, tooltips) also use the body face.
            if let Some(chain) = fonts.families.get(&FontFamily::Name(BODY.into())).cloned() {
                fonts.families.insert(FontFamily::Proportional, chain);
            }
        }
        None => {
            fonts
                .families
                .insert(FontFamily::Name(BODY.into()), fallback.clone());
        }
    }

    match body_medium {
        Some(bytes) => register(&mut fonts, "showspot-body-medium", BODY_MEDIUM, bytes, &fallback),
        None => {
            fonts
                .families
                .insert(FontFamily::Name(BODY_MEDIUM.into()), fallback.clone());
        }
    }

    ctx.set_fonts(fonts);
}
