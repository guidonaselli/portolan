#![cfg_attr(not(test), windows_subsystem = "windows")]
mod agent;
mod cli;
mod core;
mod ui;

fn icon() -> eframe::egui::IconData {
    let img = image::load_from_memory_with_format(include_bytes!("../assets/icon-256.png"), image::ImageFormat::Png).expect("bundled icon").into_rgba8();
    let (width, height) = img.dimensions();
    eframe::egui::IconData { rgba: img.into_raw(), width, height }
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    if let Some(code) = cli::run(&args) {
        std::process::exit(code);
    }
    let flag = |n: &str| args.iter().position(|a| a == n).and_then(|i| args.get(i + 1)).cloned();
    let root = flag("--root").map(std::path::PathBuf::from).or_else(|| core::workspace::Workspace::find_root(&std::env::current_dir().unwrap_or_default()));
    let shots = flag("--shots").map(std::path::PathBuf::from);
    let scale: Option<f32> = flag("--scale").and_then(|s| s.parse().ok());
    let lang = flag("--lang").and_then(|l| core::i18n::from_code(&l));
    let opts = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default().with_title("Content Studio").with_icon(icon()).with_decorations(false).with_inner_size(if shots.is_some() { [1280.0, 800.0] } else { [1360.0, 860.0] }).with_min_inner_size([900.0, 560.0]),
        persist_window: shots.is_none(),
        ..Default::default()
    };
    eframe::run_native("content-studio", opts, Box::new(move |cc| {
        if let Some(s) = scale {
            cc.egui_ctx.set_pixels_per_point(s);
        }
        let app = ui::App::new(cc, root.clone(), shots.clone());
        if let Some(l) = lang {
            core::i18n::set(l);
        }
        Ok(Box::new(app))
    }))
}
