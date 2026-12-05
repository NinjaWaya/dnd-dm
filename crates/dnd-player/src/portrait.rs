//! Character pictures. A picture stays on this device, beside the character
//! it belongs to: `portraits/<draft key>.png` for a character built here, and
//! `portraits/dm-<id>.png` for one that only the DM's server has. Pictures
//! are made small (at most [`SIDE`] pixels a side) when they are added, so
//! they load fast and take little room.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// The longest side of a kept picture, in pixels.
pub const SIDE: u32 = 768;

/// Whose picture it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Owner {
    /// A character built on this device, by its draft key.
    Draft(String),
    /// A character only the DM's server has, by its id.
    Dm(String),
}

/// The folder the pictures are kept in.
pub fn dir(store_dir: &Path) -> PathBuf {
    store_dir.join("portraits")
}

/// Where the picture of `who` is (or would be) kept.
pub fn path(store_dir: &Path, who: &Owner) -> PathBuf {
    let clean = |s: &str| s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect::<String>();
    let name = match who {
        Owner::Draft(key) => clean(key),
        Owner::Dm(id) => format!("dm-{}", clean(id)),
    };
    dir(store_dir).join(format!("{name}.png"))
}

/// Make a kept picture of an image file (JPEG, PNG or WebP): made small,
/// saved as PNG. The old picture is only replaced once the new one is written.
pub fn import(from: &Path, to: &Path) -> Result<(), String> {
    if !is_picture(from) {
        return Err("pick a JPEG, PNG or WebP picture".into());
    }
    let img = image::open(from).map_err(|e| format!("that isn't a picture this app can read ({e})"))?;
    let img = if img.width() > SIDE || img.height() > SIDE { img.resize(SIDE, SIDE, image::imageops::FilterType::Triangle) } else { img };
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = to.with_extension("tmp");
    img.to_rgba8().save_with_format(&tmp, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, to).map_err(|e| e.to_string())
}

/// True for a file name of a kind a character picture can come from: the
/// common photo formats this app reads on a computer (the phone also takes
/// HEIC, which Android reads for it).
pub fn is_picture(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).map(|e| matches!(e.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg" | "webp")).unwrap_or(false)
}

/// The kept picture at `path` as an image address for a printed sheet, or
/// None when there is none. It goes in as a JPEG on white (a kept PNG may be
/// see-through), which keeps the page small enough to print quickly.
pub fn for_print(path: &Path) -> Option<String> {
    let img = image::open(path).ok()?.to_rgba8();
    let mut flat = image::RgbImage::new(img.width(), img.height());
    for (x, y, p) in img.enumerate_pixels() {
        let a = p[3] as u32;
        let mix = |c: u8| ((c as u32 * a + 255 * (255 - a)) / 255) as u8;
        flat.put_pixel(x, y, image::Rgb([mix(p[0]), mix(p[1]), mix(p[2])]));
    }
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 85).encode_image(&flat).ok()?;
    Some(dnd_core::classic_sheet::picture_src("image/jpeg", &jpeg))
}

/// Pictures loaded for drawing, each kept until its file changes.
#[derive(Default)]
pub struct Textures {
    loaded: HashMap<PathBuf, (Option<SystemTime>, Option<egui::TextureHandle>)>,
}

impl Textures {
    /// The picture at `path` ready to draw, or None when there is none (or
    /// it can't be read). A file that changed is read again.
    pub fn get(&mut self, ctx: &egui::Context, path: &Path) -> Option<egui::TextureHandle> {
        let stamp = std::fs::metadata(path).and_then(|m| m.modified()).ok();
        if let Some((at, tex)) = self.loaded.get(path) {
            if *at == stamp {
                return tex.clone();
            }
        }
        let tex = stamp.and_then(|_| image::open(path).ok()).map(|img| {
            let rgba = img.to_rgba8();
            let size = [rgba.width() as usize, rgba.height() as usize];
            let pixels = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
            ctx.load_texture(path.display().to_string(), pixels, egui::TextureOptions::LINEAR)
        });
        self.loaded.insert(path.to_path_buf(), (stamp, tex.clone()));
        tex
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_kept_small_beside_its_character() {
        let dir = std::env::temp_dir().join(format!("dnd-portrait-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let from = dir.join("big.png");
        image::RgbaImage::from_pixel(2000, 1000, image::Rgba([200, 30, 30, 255])).save(&from).unwrap();
        let to = path(&dir, &Owner::Draft("0001".into()));
        import(&from, &to).unwrap();
        let kept = image::open(&to).unwrap();
        assert_eq!((kept.width(), kept.height()), (SIDE, SIDE / 2), "made small, the same shape");
        assert_eq!(path(&dir, &Owner::Dm("a/b".into())).file_name().unwrap(), "dm-a_b.png", "an id never makes a folder");
        assert!(import(&dir.join("missing.png"), &to).is_err());
        assert!(to.exists(), "a failed import keeps the old picture");
        let webp = dir.join("small.webp");
        image::RgbaImage::from_pixel(40, 20, image::Rgba([30, 30, 200, 255])).save(&webp).unwrap();
        import(&webp, &to).unwrap();
        assert_eq!(image::open(&to).unwrap().width(), 40, "a WebP picture is kept too");
        let gif = dir.join("moving.gif");
        std::fs::write(&gif, b"GIF89a").unwrap();
        assert!(import(&gif, &to).is_err(), "only the common photo formats");
        assert!(is_picture(Path::new("a.WEBP")) && is_picture(Path::new("b.jpg")) && !is_picture(Path::new("c.bmp")));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
