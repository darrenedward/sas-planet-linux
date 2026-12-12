mod app;
mod catalog;
mod catalog_sources;
mod config;
mod geo;
mod gps;
mod import;
mod kap_import;
mod kap_render;
mod map;
mod navigation_objects;
mod pois;
mod sources;
mod storage;
mod ui;

use eframe::egui;

const APP_ICON: &[u8] = include_bytes!("../assets/icon.png");

fn main() -> eframe::Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn,sas_planet=info")).init();
    let overrides = match config::Overrides::parse(std::env::args()) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("arguments: {e:#}\nusage: sas-planet [--base <source-id>] [--zoom <n>] [--center <lon>,<lat>] [--gps-sim]");
            std::process::exit(2);
        }
    };
    let cfg = match config::Config::load_or_create() {
        Ok(cfg) => cfg,
        Err(e) => {
            eprintln!("config: {e:#}");
            std::process::exit(1);
        }
    };
    let icon = eframe::icon_data::from_png_bytes(APP_ICON).expect("valid SAS.Planet app icon");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([640.0, 480.0])
            .with_decorations(cfg.ui.window_borders)
            .with_icon(icon)
            .with_title("SAS.Planet"),
        ..Default::default()
    };
    eframe::run_native(
        "SAS.Planet",
        options,
        Box::new(move |_cc| Ok(Box::new(app::App::new(cfg, overrides)?))),
    )
}
