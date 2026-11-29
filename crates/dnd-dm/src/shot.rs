//! Development aid: with `DND_DM_SHOT=<file.bmp>` set, the app saves a
//! picture of its own window a moment after starting and then closes. Used
//! to check the interface where the screen cannot be captured.
//! `DND_DM_SHOT_SIZE`, `DND_DM_VIEW`, `DND_DM_SELECT` and `DND_DM_CAMPAIGN`
//! choose the window size, tab, selected combatant and campaign folder;
//! `DND_DM_SHOT_POINTER=x,y` puts the mouse pointer there (in points), so
//! what only shows on hover, like the floating scroll bars, is in the picture.

use eframe::egui;

/// `DND_DM_SHOT_SIZE=900x600` opens the window at that size (in points)
/// instead of the default, to check the layout in a small window.
pub fn size_from_env() -> Option<[f32; 2]> {
    let v = std::env::var("DND_DM_SHOT_SIZE").ok()?;
    let (w, h) = v.split_once('x')?;
    Some([w.trim().parse().ok()?, h.trim().parse().ok()?])
}

#[derive(Default)]
pub struct Shot {
    path: Option<String>,
    frames: u32,
    pointer: Option<egui::Pos2>,
}

impl Shot {
    pub fn from_env() -> Self {
        let path = std::env::var("DND_DM_SHOT").ok().filter(|p| !p.is_empty());
        let pointer = path.as_ref().and_then(|_| {
            let v = std::env::var("DND_DM_SHOT_POINTER").ok()?;
            let (x, y) = v.split_once(',')?;
            Some(egui::pos2(x.trim().parse().ok()?, y.trim().parse().ok()?))
        });
        Self { path, frames: 0, pointer }
    }

    /// During a picture-taking run, the pointer stays where `DND_DM_SHOT_POINTER`
    /// says, whatever the real mouse does.
    pub fn pointer(&self, raw_input: &mut egui::RawInput) {
        if let (Some(_), Some(p)) = (&self.path, self.pointer) {
            raw_input.events.retain(|e| !matches!(e, egui::Event::PointerMoved(_) | egui::Event::PointerGone));
            raw_input.events.push(egui::Event::PointerMoved(p));
        }
    }

    pub fn tick(&mut self, ctx: &egui::Context) {
        let Some(path) = self.path.clone() else { return };
        self.frames += 1;
        // `DND_DM_SHOT_ZOOM=1.5` mimics Windows display scaling
        if self.frames == 1 {
            if let Some(z) = std::env::var("DND_DM_SHOT_ZOOM").ok().and_then(|v| v.parse::<f32>().ok()) {
                ctx.set_zoom_factor(z);
            }
        }
        ctx.request_repaint();
        if self.frames == 45 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
        }
        let image = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(img) = image {
            let (w, h) = (img.size[0], img.size[1]);
            let row = (w * 3 + 3) / 4 * 4;
            let mut out = Vec::with_capacity(54 + row * h);
            out.extend_from_slice(b"BM");
            out.extend_from_slice(&((54 + row * h) as u32).to_le_bytes());
            out.extend_from_slice(&[0; 4]);
            out.extend_from_slice(&54u32.to_le_bytes());
            out.extend_from_slice(&40u32.to_le_bytes());
            out.extend_from_slice(&(w as i32).to_le_bytes());
            out.extend_from_slice(&(h as i32).to_le_bytes());
            out.extend_from_slice(&1u16.to_le_bytes());
            out.extend_from_slice(&24u16.to_le_bytes());
            out.extend_from_slice(&[0; 24]);
            for y in (0..h).rev() {
                for x in 0..w {
                    let c = img.pixels[y * w + x];
                    out.extend_from_slice(&[c.b(), c.g(), c.r()]);
                }
                out.extend(std::iter::repeat(0).take(row - w * 3));
            }
            let _ = std::fs::write(&path, out);
            self.path = None;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}
