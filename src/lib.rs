//! DataJack: learn any topic, at the depth you choose.

pub mod books;
pub mod browser;
pub mod claude;
pub mod clipboard;
pub mod history;
pub mod paths;
pub mod settings;
pub mod teach;
pub mod ui;

/// Runs the program, whichever name it was started by.
pub fn start() -> std::io::Result<()> {
    let mut args = std::env::args_os().skip(1);
    if args.next().is_some_and(|flag| flag == books::HELPER_FLAG) {
        books::helper(args.next().unwrap_or_default().as_ref());
        return Ok(());
    }
    let (claude, store) = (claude::Claude::new(), settings::Store::standard());
    let mut app = ui::App::new(claude, ui::Colors::detect(), store);
    app.check_claude();
    app.open();
    ui::run(app)
}
