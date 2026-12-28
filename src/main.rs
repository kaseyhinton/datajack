use datajack::claude::Claude;
use datajack::ui::{App, Colors, run};

fn main() -> std::io::Result<()> {
    run(App::new(Claude::new(), Colors::detect()))
}
