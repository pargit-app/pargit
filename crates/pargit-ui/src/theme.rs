//! The theme GPUI Kit's views draw with, chiefly the diff:
//! Pargit's background, and the syntax palette chosen in `docs/proposals/diff-colors.md`.
//! The Kit tints an added or removed line with the success or danger color at 12%, and its changed words at 30%.
//! Grammar captures without a color of their own take the next shorter name's (`function.method` takes `function`),
//! or stay plain text, as variables and punctuation do.
//! Macros have their own color through `function.macro`, which Pargit added to the vendored Kit.

use std::rc::Rc;

use gpui_kit::App;
use gpui_kit::component::theme::{Theme, ThemeConfig, ThemeMode, ThemeRegistry};

const THEMES: &str = include_str!("theme.json");
const NAME: &str = "Pargit Dark";

/// Switches the Kit to Pargit's dark theme.
pub fn apply(cx: &mut App) {
    Theme::change(ThemeMode::Dark, None, cx);
    let theme = pargit_dark(cx);
    Theme::update(cx, |current| current.apply_config(&theme));
}

fn pargit_dark(cx: &mut App) -> Rc<ThemeConfig> {
    let registry = ThemeRegistry::global_mut(cx);
    if !registry.themes().contains_key(NAME) {
        registry
            .load_themes_from_str(THEMES)
            .expect("theme.json is a valid theme set");
    }
    registry.themes()[NAME].clone()
}

#[cfg(test)]
mod tests {
    use gpui_kit::component::theme::Theme;
    use gpui_kit::{Hsla, TestAppContext, rgb};

    use crate::colors::{BACKGROUND, BORDER, TEXT};

    #[gpui::test]
    fn the_diff_draws_on_pargits_background_with_the_chosen_palette(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            super::apply(cx);
            // Applying twice must not load the theme set again.
            super::apply(cx);
            let theme = Theme::global(cx);
            assert_eq!(theme.background, Hsla::from(rgb(BACKGROUND)));
            assert_eq!(theme.foreground, Hsla::from(rgb(TEXT)));
            assert_eq!(theme.border, Hsla::from(rgb(BORDER)));
            assert_eq!(theme.success, Hsla::from(rgb(0x2ea043)));
            assert_eq!(theme.danger, Hsla::from(rgb(0xf85149)));
            let color = |name: &str| {
                theme
                    .highlight_theme
                    .style(name)
                    .and_then(|style| style.color)
            };
            assert_eq!(color("keyword"), Some(Hsla::from(rgb(0xc678dd))));
            assert_eq!(color("function.method"), Some(Hsla::from(rgb(0x61afef))));
            assert_eq!(color("function.macro"), Some(Hsla::from(rgb(0x56b6c2))));
            assert_eq!(color("constant.builtin"), Some(Hsla::from(rgb(0xd19a66))));
            assert_eq!(color("comment"), Some(Hsla::from(rgb(0x9399a5))));
            assert_eq!(color("type"), Some(Hsla::from(rgb(0xe5c07b))));
            assert_eq!(color("variable"), None);
        });
    }
}
