//! What the program's windows and its plugins' windows share, so a
//! plugin's window (a viewer) looks like the program: the fonts, the scroll
//! bars, the accent color, and the spacing and alignment ([`layout`]).

pub mod fonts;
pub mod icon;
pub mod layout;
pub mod latest;
pub mod mdi;
pub mod native;

/// Solid always-visible scrollbars, or egui's thin ones that appear on hover.
pub fn apply_scrollbars(ctx: &egui::Context, always: bool) {
    let style = if always {
        // egui's "solid" bars are invisible until hovered; keep track and
        // handle drawn, a bit wider, like classic Windows scrollbars
        egui::style::ScrollStyle {
            bar_width: 10.0,
            dormant_background_opacity: 0.6,
            active_background_opacity: 0.8,
            dormant_handle_opacity: 0.75,
            active_handle_opacity: 0.9,
            ..egui::style::ScrollStyle::solid()
        }
    } else {
        egui::style::ScrollStyle::floating()
    };
    ctx.all_styles_mut(|s| s.spacing.scroll = style);
}

/// Animated effects on (egui's) or off: windows, menus and tooltips fading
/// in, collapsing sections, and scrolling to the cursor happen at once.
pub fn apply_animations(ctx: &egui::Context, on: bool) {
    let defaults = egui::Style::default();
    ctx.all_styles_mut(|s| {
        if on {
            s.animation_time = defaults.animation_time;
            s.scroll_animation = defaults.scroll_animation;
        } else {
            s.animation_time = 0.0;
            s.scroll_animation = egui::style::ScrollAnimation::none();
        }
    });
}

/// The light theme in light grey rather than egui's near white: the
/// window and panel backgrounds, text fields and buttons each a few shades
/// darker, the text darker too (drawn sharper, see [`apply_text_gamma`],
/// its letters are thinner). The dark theme stays egui's. Call it before
/// [`apply_accent`] (it leaves the selection color alone).
pub fn apply_light_grey(ctx: &egui::Context) {
    use egui::Color32;
    let gray = Color32::from_gray;
    ctx.style_mut_of(egui::Theme::Light, |s| {
        let v = &mut s.visuals;
        // egui: 248 for windows and panels, 255 for text fields
        v.panel_fill = gray(234);
        v.window_fill = gray(234);
        v.extreme_bg_color = gray(246);
        v.code_bg_color = gray(220);
        v.window_stroke.color = gray(176);
        let w = &mut v.widgets;
        // labels and separators on the background; buttons (egui: 230);
        // under the pointer (220); open menus and combo boxes (220)
        (w.noninteractive.bg_fill, w.noninteractive.weak_bg_fill) = (gray(234), gray(234));
        w.noninteractive.bg_stroke.color = gray(180);
        // text (egui: 80, on buttons 60)
        w.noninteractive.fg_stroke.color = gray(40);
        w.inactive.fg_stroke.color = gray(30);
        (w.inactive.bg_fill, w.inactive.weak_bg_fill) = (gray(218), gray(218));
        (w.hovered.bg_fill, w.hovered.weak_bg_fill) = (gray(206), gray(206));
        (w.open.bg_fill, w.open.weak_bg_fill) = (gray(208), gray(208));
    });
}

/// Letters drawn for the theme in use: egui's coverage gamma (0.55, the
/// faint edges stronger) for light text on a dark background, the coverage as
/// it is (1.0) for dark text on a light one, which 0.55 surrounds with a
/// blurred halo. Call it every frame: a change has the letters drawn again
/// from the next frame on (epaint patched, see `third_party/epaint`).
pub fn apply_text_gamma(ctx: &egui::Context) {
    use egui::epaint::image::{coverage_gamma, set_coverage_gamma};
    let gamma = if ctx.style().visuals.dark_mode { 0.55 } else { 1.0 };
    if coverage_gamma() != gamma {
        set_coverage_gamma(gamma);
        ctx.request_repaint();
    }
}

/// The accent colors of the light and the dark theme: the color of what is
/// selected or active (the cursor row, the active path bar, selected tabs
/// and buttons, text selections), with readable text on it. `None` gives
/// that theme its own.
pub fn apply_accent(ctx: &egui::Context, light: Option<[u8; 3]>, dark: Option<[u8; 3]>) {
    for (theme, accent) in [(egui::Theme::Light, light), (egui::Theme::Dark, dark)] {
        let own = theme.default_visuals().selection;
        let selection = match accent {
            None => own,
            Some([r, g, b]) => {
                let fill = egui::Color32::from_rgb(r, g, b);
                egui::style::Selection { bg_fill: fill, stroke: egui::Stroke::new(own.stroke.width, readable_on(fill)) }
            }
        };
        ctx.style_mut_of(theme, |s| s.visuals.selection = selection);
    }
}

/// Text that reads well on `bg`: near black on light colors, white on dark.
pub fn readable_on(bg: egui::Color32) -> egui::Color32 {
    let luma = 0.299 * f32::from(bg.r()) + 0.587 * f32::from(bg.g()) + 0.114 * f32::from(bg.b());
    if luma > 150.0 {
        egui::Color32::from_gray(20)
    } else {
        egui::Color32::WHITE
    }
}

/// An accent color as text, `#rrggbb` (how the program tells plugins).
pub fn accent_text(accent: Option<[u8; 3]>) -> String {
    accent.map(|[r, g, b]| format!("#{r:02x}{g:02x}{b:02x}")).unwrap_or_default()
}

/// An accent color from `#rrggbb`; `None` for anything else (the theme's).
pub fn parse_accent(s: &str) -> Option<[u8; 3]> {
    let hex = s.trim().strip_prefix('#')?;
    if hex.len() != 6 {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

/// Scroll areas follow the scroll style chosen in [`apply_scrollbars`].
pub fn scroll_bar_visibility(ui: &egui::Ui) -> egui::scroll_area::ScrollBarVisibility {
    if ui.style().spacing.scroll.floating {
        egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded
    } else {
        egui::scroll_area::ScrollBarVisibility::AlwaysVisible
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accent_colors() {
        assert_eq!(parse_accent(&accent_text(Some([220, 120, 30]))), Some([220, 120, 30]));
        assert_eq!(accent_text(None), "");
        assert_eq!(parse_accent(""), None);
        assert_eq!(parse_accent("#12345"), None);
        assert_eq!(parse_accent("#zz0000"), None);
        assert_eq!(readable_on(egui::Color32::from_rgb(255, 230, 120)), egui::Color32::from_gray(20));
        assert_eq!(readable_on(egui::Color32::from_rgb(20, 60, 140)), egui::Color32::WHITE);

        // each theme its own color
        let ctx = egui::Context::default();
        apply_accent(&ctx, Some([220, 120, 30]), Some([40, 90, 200]));
        ctx.set_theme(egui::Theme::Light);
        assert_eq!(ctx.style().visuals.selection.bg_fill, egui::Color32::from_rgb(220, 120, 30));
        ctx.set_theme(egui::Theme::Dark);
        assert_eq!(ctx.style().visuals.selection.bg_fill, egui::Color32::from_rgb(40, 90, 200));
        // one custom, the other the theme's own
        apply_accent(&ctx, Some([220, 120, 30]), None);
        assert_eq!(ctx.style().visuals.selection, egui::Visuals::dark().selection);
        ctx.set_theme(egui::Theme::Light);
        assert_eq!(ctx.style().visuals.selection.bg_fill, egui::Color32::from_rgb(220, 120, 30));
    }
}
