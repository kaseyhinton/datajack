//! The bar shown while Claude works: one colour that fills up over a row of dots.

use ratatui::style::Style;

use super::theme::Theme;

/// How full the bar is when nobody knows how much is left: quick at first, then ever slower, and
/// never quite there. `usual` is about how long such work takes, in seconds.
pub fn guess(seconds: f32, usual: f32) -> f32 {
    0.96 * (1.0 - (-1.6 * seconds / usual).exp())
}

/// The bar, from 0 for empty to 1 for full. Its front moves by eighths of a column.
pub fn bar(theme: &Theme, full: f32, width: usize) -> Vec<(String, Style)> {
    const PARTS: [&str; 8] = ["", "▏", "▎", "▍", "▌", "▋", "▊", "▉"];
    let eighths = (full.clamp(0.0, 1.0) * (width * 8) as f32) as usize;
    let mut fill = "█".repeat(eighths / 8);
    fill += PARTS[eighths % 8];
    let left = width - eighths.div_ceil(8);
    vec![(fill, theme.heading()), ("·".repeat(left), theme.faint())]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::Colors;

    fn text(full: f32, width: usize) -> String {
        let row = bar(&Theme::new(Colors::Full), full, width);
        row.into_iter().map(|(text, _)| text).collect()
    }

    #[test]
    fn a_guess_only_grows_and_never_claims_to_be_done() {
        let steps: Vec<f32> = (0..200).map(|s| guess(s as f32, 20.0)).collect();
        assert_eq!(steps[0], 0.0);
        assert!(steps.windows(2).all(|w| w[0] <= w[1]));
        assert!(steps[20] > 0.6 && steps[199] < 0.97);
    }

    #[test]
    fn it_has_one_colour() {
        let theme = Theme::new(Colors::Full);
        for part in 0..=100 {
            let row = bar(&theme, part as f32 / 100.0, 40);
            assert_eq!(row.len(), 2);
            assert_eq!(row[0].1, theme.heading());
        }
    }

    #[test]
    fn the_fill_takes_the_place_of_the_dots() {
        assert_eq!(text(0.0, 6), "······");
        assert_eq!(text(0.5, 6), "███···");
        assert_eq!(text(0.75, 6), "████▌·");
        assert_eq!(text(1.0, 6), "██████");
    }

    #[test]
    fn it_always_has_the_same_width() {
        for width in [0, 1, 7, 88] {
            for part in 0..=100 {
                assert_eq!(text(part as f32 / 100.0, width).chars().count(), width);
            }
        }
    }
}
