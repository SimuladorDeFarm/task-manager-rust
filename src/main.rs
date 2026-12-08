mod app;
mod model;
mod sound;
mod storage;
mod theme;
mod widgets;

use eframe::egui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Tareas")
            .with_app_id("tasks_app")
            .with_inner_size([860.0, 760.0])
            .with_min_inner_size([420.0, 320.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Tareas",
        options,
        Box::new(|cc| Ok(Box::new(app::TasksApp::new(cc)))),
    )
}
