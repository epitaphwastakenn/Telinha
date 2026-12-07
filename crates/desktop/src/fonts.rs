//! Where GPUI puts a line's baseline: DirectWrite's line metrics of the family (its
//! `baseline` and `height` for one line), which the web view's own font metrics do not
//! match. The Svelte side declares each face of the family again with these as
//! `ascent-override` and `descent-override`, so text sits in its line box exactly as
//! GPUI lays it out.

use serde::Serialize;
#[cfg(windows)]
use windows::Win32::Graphics::DirectWrite::*;
#[cfg(windows)]
use windows::core::{BOOL, HSTRING, w};

#[derive(Serialize)]
pub struct Face {
    /// Full name and PostScript name, for CSS `local()`.
    full: String,
    postscript: String,
    weight: i32,
    italic: bool,
    /// DirectWrite's width class, 1 (ultra-condensed) to 9 (ultra-expanded); 5 is normal.
    stretch: i32,
}

#[derive(Serialize)]
pub struct LineMetrics {
    family: String,
    /// Baseline and descent below it, as fractions of the font size.
    ascent: f32,
    descent: f32,
    faces: Vec<Face>,
}

#[cfg(windows)]
fn measure(factory: &IDWriteFactory, family: &str) -> windows::core::Result<(f32, f32)> {
    const SIZE: f32 = 100.;
    unsafe {
        let format = factory.CreateTextFormat(
            &HSTRING::from(family),
            None,
            DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            SIZE,
            w!("en-us"),
        )?;
        let text: Vec<u16> = "Ag".encode_utf16().collect();
        let layout = factory.CreateTextLayout(&text, &format, f32::MAX, f32::MAX)?;
        let mut metrics = [DWRITE_LINE_METRICS::default(); 4];
        let mut count = 0u32;
        layout.GetLineMetrics(Some(&mut metrics), &mut count)?;
        let line = metrics[0];
        Ok((line.baseline / SIZE, (line.height - line.baseline) / SIZE))
    }
}

#[cfg(windows)]
fn info(font: &IDWriteFont, id: DWRITE_INFORMATIONAL_STRING_ID) -> Option<String> {
    unsafe {
        let mut strings = None;
        let mut exists = BOOL(0);
        font.GetInformationalStrings(id, &mut strings, &mut exists).ok()?;
        let strings = strings.filter(|_| exists.as_bool())?;
        let len = strings.GetStringLength(0).ok()? as usize;
        let mut buf = vec![0u16; len + 1];
        strings.GetString(0, &mut buf).ok()?;
        Some(String::from_utf16_lossy(&buf[..len]))
    }
}

#[cfg(windows)]
fn faces(factory: &IDWriteFactory, family: &str) -> Vec<Face> {
    let mut out = Vec::new();
    unsafe {
        let mut collection = None;
        if factory.GetSystemFontCollection(&mut collection, false).is_err() {
            return out;
        }
        let Some(collection) = collection else { return out };
        let mut index = 0u32;
        let mut exists = BOOL(0);
        if collection.FindFamilyName(&HSTRING::from(family), &mut index, &mut exists).is_err() || !exists.as_bool() {
            return out;
        }
        let Ok(found) = collection.GetFontFamily(index) else { return out };
        for i in 0..found.GetFontCount() {
            let Ok(font) = found.GetFont(i) else { continue };
            if font.GetSimulations() != DWRITE_FONT_SIMULATIONS_NONE {
                continue;
            }
            let full = info(&font, DWRITE_INFORMATIONAL_STRING_FULL_NAME);
            let postscript = info(&font, DWRITE_INFORMATIONAL_STRING_POSTSCRIPT_NAME);
            if let (Some(full), Some(postscript)) = (full, postscript) {
                out.push(Face {
                    full,
                    postscript,
                    weight: font.GetWeight().0,
                    italic: font.GetStyle() != DWRITE_FONT_STYLE_NORMAL,
                    stretch: font.GetStretch().0,
                });
            }
        }
    }
    out
}

/// GPUI's line metrics of each family, with its faces. Only Windows has DirectWrite: the
/// phone gets none, and the web view's own metrics stand.
#[tauri::command]
pub async fn font_metrics(families: Vec<String>) -> Vec<LineMetrics> {
    #[cfg(windows)]
    return tauri::async_runtime::spawn_blocking(move || metrics_of(families)).await.unwrap_or_default();
    #[cfg(not(windows))]
    {
        let _ = families;
        Vec::new()
    }
}

#[cfg(windows)]
fn metrics_of(families: Vec<String>) -> Vec<LineMetrics> {
    let Ok(factory) = (unsafe { DWriteCreateFactory::<IDWriteFactory>(DWRITE_FACTORY_TYPE_SHARED) }) else {
        return Vec::new();
    };
    families
        .into_iter()
        .filter_map(|family| {
            let (ascent, descent) = measure(&factory, &family).ok()?;
            let faces = faces(&factory, &family);
            Some(LineMetrics { family, ascent, descent, faces })
        })
        .collect()
}
