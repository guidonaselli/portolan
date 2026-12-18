//! Review tooling: F12 saves the rendered frame, and `--shots <folder>` walks a fixed list of scenes and saves one PNG each, so a design review sees real pixels (the window may be hidden or off-screen).
use super::Route;
use eframe::egui::{self, ScreenshotCallback, ViewportCommand};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub type Slot = Arc<Mutex<Option<Arc<egui::ColorImage>>>>;

pub fn request(ctx: &egui::Context, slot: &Slot) {
    let slot = slot.clone();
    ctx.send_viewport_cmd(ViewportCommand::Screenshot(ScreenshotCallback::new(move |img| {
        *slot.lock().unwrap() = Some(img);
    })));
}

pub struct Scene {
    pub name: String,
    pub route: Route,
    pub sheet: Option<String>,
    pub dark: bool,
    /// pointer position in points and whether the primary button is held, to capture hover and pressed states
    pub pointer: Option<(f32, f32, bool)>,
}

pub struct Run {
    dir: PathBuf,
    scenes: Vec<Scene>,
    at: usize,
    settle: u32,
    asked: bool,
    slot: Slot,
}

pub fn save(dir: &std::path::Path, name: &str, img: &egui::ColorImage) {
    let _ = std::fs::create_dir_all(dir);
    let [w, h] = img.resolution();
    let mut rgba = Vec::with_capacity(w * h * 4);
    for c in img.pixels() {
        rgba.extend_from_slice(&c.to_array());
    }
    if let Some(buf) = image::RgbaImage::from_raw(w as u32, h as u32, rgba) {
        let _ = buf.save(dir.join(format!("{name}.png")));
    }
}

impl Run {
    pub fn new(dir: PathBuf, scenes: Vec<Scene>) -> Self {
        Self { dir, scenes, at: 0, settle: 0, asked: false, slot: Default::default() }
    }

    /// Returns the scene to show now, and whether the run is over.
    pub fn step(&mut self, ctx: &egui::Context) -> (Option<&Scene>, bool) {
        if self.at >= self.scenes.len() {
            return (None, true);
        }
        let shot = self.slot.lock().unwrap().take();
        if let Some(img) = shot {
            save(&self.dir, &self.scenes[self.at].name, &img);
            self.at += 1;
            self.settle = 0;
            self.asked = false;
            return (self.scenes.get(self.at), self.at >= self.scenes.len());
        }
        self.settle += 1;
        ctx.request_repaint();
        // about 1.2 s of frames, so every entrance has finished
        if self.settle > 75 && !self.asked {
            self.asked = true;
            request(ctx, &self.slot);
        }
        (self.scenes.get(self.at), false)
    }
}
