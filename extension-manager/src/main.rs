mod app;
mod extension;
mod store;
mod utils;

use eframe::NativeOptions;

fn main() -> Result<(), eframe::Error> {
    env_logger::init();

    let options = NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([600.0, 500.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Rustify Extension Manager",
        options,
        Box::new(|_cc| Box::new(app::ExtensionManagerApp::new())),
    )
}
