use datajack::claude::Claude;
use datajack::ui::{App, Colors, run};

fn main() -> std::io::Result<()> {
    let mut app = App::new(Claude::new(), Colors::detect());
    app.check_claude();
    run(app)
}
