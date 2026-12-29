//! The screens.

mod app;
mod books;
mod brain;
mod doc;
mod draw;
mod input;
mod motion;
mod opening;
mod picker;
mod practice;
mod practice_views;
mod run;
mod theme;
mod views;

pub use app::{Act, App, Screen};
pub use draw::draw;
pub use motion::Motion;
pub use run::run;
pub use theme::{Colors, Theme};
