use datajack::books;
use datajack::claude::Claude;
use datajack::settings::Store;
use datajack::ui::{App, Colors, run};

fn main() -> std::io::Result<()> {
    let mut args = std::env::args_os().skip(1);
    if args.next().is_some_and(|flag| flag == books::HELPER_FLAG) {
        books::helper(args.next().unwrap_or_default().as_ref());
        return Ok(());
    }
    let mut app = App::new(Claude::new(), Colors::detect(), Store::standard());
    app.check_claude();
    app.open();
    run(app)
}
