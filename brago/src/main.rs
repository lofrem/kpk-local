mod app;
mod config;
mod model;
mod storage;

use app::CounterApp;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([980.0, 720.0])
            .with_min_inner_size([760.0, 560.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Счётчик «ДА»",
        options,
        Box::new(|cc| Ok(Box::new(CounterApp::new(cc)))),
    )
}
