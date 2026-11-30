//! A [`Theme`] applied to egui.
//!
//! egui draws every widget from one `Visuals` struct with a style per
//! interaction state; a theme has the same idea with different names. This
//! module maps one onto the other and adds what each desktop's
//! [`ControlStyle`] does differently: shadows, the caret, sliders, check
//! boxes, scroll bars and the type ramp.

use egui::{Color32, CornerRadius, Margin, Shadow, Stroke, Visuals};

use crate::theme::{Color, ControlStyle, Theme, WidgetState};

/// A theme colour as egui's.
pub fn color32(color: Color) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r, color.g, color.b, color.a)
}

/// egui's colour as a theme's. Translucent ones went through egui's
/// premultiplied storage and may differ by a step.
pub fn from_color32(color: Color32) -> Color {
    let [r, g, b, a] = color.to_srgba_unmultiplied();
    Color::rgba(r, g, b, a)
}

use color32 as c;

/// White or black, whichever reads on `fill` (an accent): a theme's own
/// accent text may not suit the system accent it picked up.
pub fn text_on(fill: Color32) -> Color32 {
    let luminance = (0.2126 * fill.r() as f32 + 0.7152 * fill.g() as f32 + 0.0722 * fill.b() as f32) / 255.0;
    if luminance > 0.55 {
        Color32::BLACK
    } else {
        Color32::WHITE
    }
}

/// What an application adds to a theme.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Options {
    /// egui's zoom, on top of the system's scale: 0.5 to 3.0.
    pub ui_scale: f32,
    /// Alpha for window and pane backgrounds (1.0 = opaque), for a window
    /// that lets the desktop show through. Leave it at 1.0 with a backdrop:
    /// [`Theme::apply_backdrop`] has thinned the fills already.
    pub window_alpha: f32,
}

impl Default for Options {
    fn default() -> Self {
        Self { ui_scale: 1.0, window_alpha: 1.0 }
    }
}

/// Apply `theme` to an egui context: visuals, spacing, text sizes, zoom.
/// The fonts themselves are the application's to load
/// ([`Theme::fonts`](crate::theme::Fonts) names them, and
/// [`crate::platform::fonts`] finds them).
///
/// Menus, windows inside egui and tooltips take the opaque
/// [`Theme::overlay`] colours: they float over other content and get no
/// backdrop of their own.
pub fn apply(ctx: &egui::Context, theme: &Theme, options: &Options) {
    let overlay = c(theme.overlay.back);
    let t = theme;
    let mut v = if t.dark { Visuals::dark() } else { Visuals::light() };
    let radius = CornerRadius::same(t.metrics.button_radius.round().clamp(0.0, 20.0) as u8);
    let win_radius = CornerRadius::same(t.metrics.window_radius.round().clamp(0.0, 20.0) as u8);

    v.override_text_color = Some(c(t.window.text));
    v.panel_fill = c(t.window.back);
    v.window_fill = overlay;
    v.window_stroke = Stroke::new(t.metrics.border_width, c(t.overlay.border));
    v.window_corner_radius = win_radius;
    v.menu_corner_radius = if t.metrics.overlay_radius > 0.0 {
        CornerRadius::same(t.metrics.overlay_radius.round().clamp(0.0, 20.0) as u8)
    } else {
        radius
    };
    v.extreme_bg_color = c(t.edit.normal.back);
    v.text_edit_bg_color = Some(c(t.edit.normal.back));
    v.faint_bg_color = c(t.window.client_back);
    v.code_bg_color = c(t.window.client_back);
    v.hyperlink_color = c(t.link);
    v.error_fg_color = c(t.error);
    v.warn_fg_color = c(t.warning);
    v.selection.bg_fill = c(t.selection);
    v.selection.stroke = Stroke::new(1.0, c(t.accent));
    v.window_shadow =
        Shadow { offset: [0, 4], blur: 12, spread: 0, color: Color32::from_black_alpha(if t.dark { 110 } else { 50 }) };
    v.popup_shadow =
        Shadow { offset: [0, 3], blur: 8, spread: 0, color: Color32::from_black_alpha(if t.dark { 90 } else { 40 }) };

    let set = |w: &mut egui::style::WidgetVisuals, state: WidgetState| {
        let b = t.button.get(state);
        w.bg_fill = c(b.back);
        w.weak_bg_fill = c(b.back);
        w.bg_stroke = Stroke::new(t.metrics.border_width, c(b.border));
        w.fg_stroke = Stroke::new(1.0, c(b.text));
        w.corner_radius = radius;
    };
    set(&mut v.widgets.inactive, WidgetState::Normal);
    set(&mut v.widgets.hovered, WidgetState::Hover);
    set(&mut v.widgets.active, WidgetState::Pressed);
    set(&mut v.widgets.open, WidgetState::Pressed);
    // egui draws `strong` text in the pressed widget's text colour, on the
    // window body, where that colour may not be readable.
    v.widgets.active.fg_stroke.color = c(t.strong_text());
    // Labels, separators and frames.
    v.widgets.noninteractive.bg_fill = c(t.window.back);
    v.widgets.noninteractive.weak_bg_fill = c(t.window.client_back);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, c(t.window.separator));
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, c(t.window.text));
    v.widgets.noninteractive.corner_radius = radius;

    if options.window_alpha < 1.0 {
        let a = options.window_alpha;
        v.panel_fill = v.panel_fill.gamma_multiply(a);
        v.extreme_bg_color = v.extreme_bg_color.gamma_multiply(a.max(0.3));
        v.text_edit_bg_color = v.text_edit_bg_color.map(|c| c.gamma_multiply(a.max(0.3)));
        v.faint_bg_color = v.faint_bg_color.gamma_multiply(a);
    }
    let controls = t.metrics.controls;
    match controls {
        ControlStyle::Classic => {}
        ControlStyle::Fluent => fluent_visuals(&mut v, t),
        ControlStyle::Mac => mac_visuals(&mut v, t),
        ControlStyle::Breeze => breeze_visuals(&mut v, t),
        ControlStyle::Adwaita => adwaita_visuals(&mut v, t),
    }
    // egui keeps a dark and a light style and picks one per window by the
    // system theme that window reports; `set_visuals` fills only the one
    // in use at the moment. A window reporting the other theme (a light
    // system under a dark theme, or the system theme changing)
    // then drew with egui's defaults. Both get the theme, and the choice
    // is pinned to the theme's own darkness.
    ctx.set_theme(if t.dark { egui::Theme::Dark } else { egui::Theme::Light });
    ctx.all_styles_mut(|s| s.visuals = v.clone());
    ctx.all_styles_mut(|s| {
        let sp = t.metrics.spacing.clamp(0.0, 24.0);
        let pad = t.metrics.padding.clamp(0.0, 24.0);
        s.spacing.item_spacing = egui::vec2(sp, sp * 0.75);
        s.spacing.button_padding = egui::vec2(pad + 2.0, pad * 0.5 + 1.0);
        s.spacing.window_margin = Margin::same(8);
        s.spacing.menu_margin = Margin::same(4);
        s.spacing.interact_size.y = (t.fonts.size * 2.0).max(22.0);
        s.interaction.tooltip_delay = 0.35;
        s.text_styles.insert(egui::TextStyle::Body, egui::FontId::proportional(t.fonts.size * 1.33));
        s.text_styles.insert(egui::TextStyle::Button, egui::FontId::proportional(t.fonts.size * 1.33));
        s.text_styles.insert(egui::TextStyle::Small, egui::FontId::proportional(t.fonts.size * 1.1));
        s.text_styles.insert(egui::TextStyle::Heading, egui::FontId::proportional(t.fonts.size * 1.8));
        s.text_styles.insert(egui::TextStyle::Monospace, egui::FontId::monospace(t.fonts.size * 1.25));
        if t.metrics.control_height > 0.0 {
            s.spacing.interact_size.y = t.metrics.control_height.clamp(16.0, 64.0);
        }
        match controls {
            ControlStyle::Classic => {}
            ControlStyle::Fluent => fluent_spacing(s, t),
            ControlStyle::Mac => mac_spacing(s, t),
            ControlStyle::Breeze => breeze_spacing(s, t),
            ControlStyle::Adwaita => adwaita_spacing(s, t),
        }
        // egui 0.37 rubber-bands trackpad scrolling past the edge. The
        // spring redraws a whole settings page every frame while it
        // settles, which stutters badly on a long one; a mouse wheel (Windows)
        // never triggers it. Stop at the edge as before. After the
        // desktops' spacing, which replaces the whole scroll style.
        s.spacing.scroll.kinetic.rubber_band = false;
    });
    ctx.set_zoom_factor(options.ui_scale.clamp(0.5, 3.0));
}

/// No control grows under the pointer.
fn keep_size(v: &mut Visuals) {
    let w = &mut v.widgets;
    for state in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
        state.expansion = 0.0;
    }
}

/// WinUI 3's conventions on top of the colours [`apply`] mapped.
fn fluent_visuals(v: &mut Visuals, t: &Theme) {
    // WinUI controls change fill, never size, between states.
    keep_size(v);
    // Secondary text (hints, captions): TextFillColorSecondary, about
    // three quarters of the way from the base to the primary text.
    // Mixed from the menus' colour: under Mica `window.back` is clear, and
    // the text came out half transparent.
    v.weak_text_color = Some(c(t.overlay.back.lerp(t.window.text, 0.75)));
    // The caret is a 1 px line in the text colour, not the accent.
    v.text_cursor.stroke = Stroke::new(1.0, c(t.window.text));
    // The part of a slider's track before the thumb is accent-filled.
    v.slider_trailing_fill = true;
    // Flyouts sit at elevation 32, windows and dialogs at 128: Fluent 2's
    // shadow16 and shadow28 key shadows, twice as dark on dark themes.
    let alpha = if t.dark { 71 } else { 36 };
    v.popup_shadow = Shadow { offset: [0, 8], blur: 16, spread: 0, color: Color32::from_black_alpha(alpha) };
    v.window_shadow = Shadow { offset: [0, 14], blur: 28, spread: 0, color: Color32::from_black_alpha(alpha) };
}

/// WinUI 3's sizes; the 32 px control height comes from
/// `metrics.control_height`.
fn fluent_spacing(s: &mut egui::Style, t: &Theme) {
    let body = t.fonts.size * 1.33;
    let sp = &mut s.spacing;
    // ButtonPadding is 11,5,11,6 (ComboBoxPadding 12,5,0,7); 10
    // across keeps a row of several controls from crowding a narrow
    // window, and the 32 px height comes from `control_height` either way.
    sp.button_padding = egui::vec2(10.0, 5.0);
    // 8 px between controls side by side; rows of 32 px controls 4 px apart.
    sp.item_spacing = egui::vec2(8.0, 4.0);
    // MenuFlyoutPresenter: items inset 4 px from the flyout's edge.
    sp.menu_margin = Margin::same(4);
    // WinUI's check box is 20 px with a 12 px glyph, 8 px from its label;
    // egui sizes combo box arrows from the same setting, and at 20 they
    // would be twice WinUI's chevron, so 16 / 10.
    sp.icon_width = 16.0;
    sp.icon_width_inner = 10.0;
    sp.icon_spacing = 8.0;
    // SliderTrackThemeHeight 4.
    sp.slider_rail_height = 4.0;
    // ScrollBar: a 2 px indicator that widens to a 6 px thumb under the
    // pointer, 2 px off the edge, the thumb at least 30 px long.
    sp.scroll = egui::style::ScrollStyle {
        bar_width: 6.0,
        floating_width: 2.0,
        bar_inner_margin: 2.0,
        bar_outer_margin: 2.0,
        handle_min_length: 30.0,
        dormant_handle_opacity: 0.35,
        active_handle_opacity: 0.55,
        interact_handle_opacity: 0.7,
        interact_background_opacity: 0.3,
        ..egui::style::ScrollStyle::floating()
    };
    // The type ramp: caption 12, body 14, subtitle 20 (for a 14 px body).
    s.text_styles.insert(egui::TextStyle::Small, egui::FontId::proportional(body * 12.0 / 14.0));
    s.text_styles.insert(egui::TextStyle::Heading, egui::FontId::proportional(body * 20.0 / 14.0));
}

/// AppKit's conventions (Apple's Human Interface Guidelines) on top of the
/// colours [`apply`] mapped.
fn mac_visuals(v: &mut Visuals, t: &Theme) {
    // AppKit controls never grow under the pointer.
    keep_size(v);
    // secondaryLabelColor: hints and captions. Mixed from the menus'
    // colour: under a backdrop `window.back` is clear, and the text came
    // out half transparent.
    v.weak_text_color = Some(c(t.overlay.back.lerp(t.window.text, 0.6)));
    // Since macOS 14 the insertion point takes the accent colour.
    v.text_cursor.stroke = Stroke::new(1.5, c(t.accent));
    // A slider's track is accent-filled up to the knob.
    v.slider_trailing_fill = true;
    // Menus and popovers float on a wide, soft shadow; windows on a deeper one.
    let alpha = if t.dark { 120 } else { 50 };
    v.popup_shadow = Shadow { offset: [0, 6], blur: 20, spread: 0, color: Color32::from_black_alpha(alpha) };
    v.window_shadow = Shadow { offset: [0, 12], blur: 32, spread: 0, color: Color32::from_black_alpha(alpha) };
}

/// AppKit's sizes at the regular control size; the 24 pt control height
/// comes from `metrics.control_height`.
fn mac_spacing(s: &mut egui::Style, t: &Theme) {
    let body = t.fonts.size * 1.33;
    let sp = &mut s.spacing;
    sp.button_padding = egui::vec2(10.0, 3.0);
    // 8 pt between controls side by side, 6 pt between rows.
    sp.item_spacing = egui::vec2(8.0, 6.0);
    // Menu items are inset 5 pt from the menu's edge.
    sp.menu_margin = Margin::same(5);
    // A 14 pt check box with its mark, 6 pt from its label.
    sp.icon_width = 14.0;
    sp.icon_width_inner = 8.0;
    sp.icon_spacing = 6.0;
    sp.slider_rail_height = 4.0;
    // Overlay scroll bars: a thin rounded thumb over the content that
    // widens under the pointer.
    sp.scroll = egui::style::ScrollStyle {
        bar_width: 8.0,
        floating_width: 4.0,
        bar_inner_margin: 2.0,
        bar_outer_margin: 2.0,
        handle_min_length: 24.0,
        dormant_handle_opacity: 0.25,
        active_handle_opacity: 0.5,
        interact_handle_opacity: 0.7,
        interact_background_opacity: 0.0,
        ..egui::style::ScrollStyle::floating()
    };
    // The type ramp at a 13 pt body: small 11, title 17.
    s.text_styles.insert(egui::TextStyle::Small, egui::FontId::proportional(body * 11.0 / 13.0));
    s.text_styles.insert(egui::TextStyle::Heading, egui::FontId::proportional(body * 17.0 / 13.0));
}

/// Breeze's conventions on top of the colours [`apply`] mapped.
fn breeze_visuals(v: &mut Visuals, t: &Theme) {
    keep_size(v);
    // ForegroundInactive, which Breeze uses for hints.
    v.weak_text_color = Some(c(t.window.text_disabled));
    v.text_cursor.stroke = Stroke::new(1.0, c(t.window.text));
    // The groove is accent-filled up to the handle.
    v.slider_trailing_fill = true;
    let alpha = if t.dark { 110 } else { 60 };
    v.popup_shadow = Shadow { offset: [0, 4], blur: 16, spread: 0, color: Color32::from_black_alpha(alpha) };
    v.window_shadow = Shadow { offset: [0, 8], blur: 32, spread: 0, color: Color32::from_black_alpha(alpha) };
}

/// Breeze's sizes (its `breezemetrics.h`).
fn breeze_spacing(s: &mut egui::Style, t: &Theme) {
    let body = t.fonts.size * 1.33;
    let sp = &mut s.spacing;
    // Button_MarginWidth 6 inside a 2 px frame; Layout_DefaultSpacing 6.
    sp.button_padding = egui::vec2(8.0, 6.0);
    sp.item_spacing = egui::vec2(6.0, 6.0);
    sp.menu_margin = Margin::same(4);
    // CheckBox_Size 20, of which the box itself is 16.
    sp.icon_width = 16.0;
    sp.icon_width_inner = 10.0;
    sp.icon_spacing = 6.0;
    // Slider_GrooveThickness 6.
    sp.slider_rail_height = 6.0;
    // Scroll bars take their own space beside the content: a groove with
    // an 8 px slider in it, at least 20 px long.
    sp.scroll = egui::style::ScrollStyle {
        bar_width: 8.0,
        handle_min_length: 20.0,
        bar_inner_margin: 4.0,
        bar_outer_margin: 4.0,
        // In the text colour: a button's is nearly the groove's.
        foreground_color: true,
        ..egui::style::ScrollStyle::solid()
    };
    // Kirigami's headings and captions: 1.35 and 0.85 of the body.
    s.text_styles.insert(egui::TextStyle::Small, egui::FontId::proportional(body * 0.85));
    s.text_styles.insert(egui::TextStyle::Heading, egui::FontId::proportional(body * 1.35));
}

/// libadwaita's conventions on top of the colours [`apply`] mapped.
fn adwaita_visuals(v: &mut Visuals, t: &Theme) {
    keep_size(v);
    // `.dim-label` is the text at 55 %; the theme's is a little stronger.
    v.weak_text_color = Some(c(t.window.text_disabled));
    v.text_cursor.stroke = Stroke::new(1.0, c(t.accent));
    // The trough is accent-filled up to the knob.
    v.slider_trailing_fill = true;
    // Controls are filled and have no outline.
    for state in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        state.bg_stroke = Stroke::NONE;
    }
    let alpha = if t.dark { 120 } else { 40 };
    v.popup_shadow = Shadow { offset: [0, 2], blur: 14, spread: 2, color: Color32::from_black_alpha(alpha) };
    v.window_shadow = Shadow { offset: [0, 3], blur: 28, spread: 4, color: Color32::from_black_alpha(alpha) };
}

/// libadwaita's sizes; the 34 px control height comes from
/// `metrics.control_height`.
fn adwaita_spacing(s: &mut egui::Style, t: &Theme) {
    let body = t.fonts.size * 1.33;
    let sp = &mut s.spacing;
    sp.button_padding = egui::vec2(10.0, 5.0);
    sp.item_spacing = egui::vec2(6.0, 6.0);
    sp.menu_margin = Margin::same(6);
    // A 14 px mark in a 20 px check box.
    sp.icon_width = 20.0;
    sp.icon_width_inner = 14.0;
    sp.icon_spacing = 8.0;
    sp.slider_rail_height = 10.0;
    // Overlay scroll bars: a 3 px indicator that widens to 8 px under the
    // pointer, at least 40 px long.
    sp.scroll = egui::style::ScrollStyle {
        bar_width: 8.0,
        floating_width: 3.0,
        bar_inner_margin: 3.0,
        bar_outer_margin: 3.0,
        handle_min_length: 40.0,
        dormant_handle_opacity: 0.2,
        active_handle_opacity: 0.4,
        interact_handle_opacity: 0.6,
        interact_background_opacity: 0.1,
        ..egui::style::ScrollStyle::floating()
    };
    // `.caption` is 82 % of the body, `.title-3` 136 %.
    s.text_styles.insert(egui::TextStyle::Small, egui::FontId::proportional(body * 0.82));
    s.text_styles.insert(egui::TextStyle::Heading, egui::FontId::proportional(body * 1.36));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{Backdrop, Preset};

    fn themes() -> impl Iterator<Item = Theme> {
        Preset::ALL.into_iter().flat_map(|p| [p.theme(true), p.theme(false)])
    }

    #[test]
    fn colours_convert_both_ways() {
        // Opaque colours are exact; translucent ones go through egui's
        // premultiplied storage and may move by one step.
        let col = Color::rgb(10, 20, 30);
        assert_eq!(from_color32(color32(col)), col);
        let translucent = from_color32(color32(Color::rgba(10, 20, 30, 200)));
        assert_eq!(translucent.a, 200);
        assert!((translucent.b as i32 - 30).abs() <= 1);
    }

    #[test]
    fn menus_and_secondary_text_stay_opaque_under_transparency_and_backdrops() {
        for mut theme in themes() {
            let name = theme.name.clone();
            theme.apply_backdrop(Backdrop::Acrylic);
            let ctx = egui::Context::default();
            apply(&ctx, &theme, &Options { window_alpha: 0.4, ..Options::default() });
            let v = &ctx.global_style().visuals;
            assert_eq!(v.window_fill.a(), 255, "{name}");
            assert_eq!(v.weak_text_color.expect("set by the style").a(), 255, "{name}");
            assert!(v.panel_fill.a() < 255, "{name}");
        }
    }

    #[test]
    fn both_of_eguis_styles_get_the_theme() {
        for theme in themes() {
            let ctx = egui::Context::default();
            apply(&ctx, &theme, &Options::default());
            for which in [egui::Theme::Dark, egui::Theme::Light] {
                let style = ctx.style_of(which);
                assert_eq!(style.visuals.panel_fill, color32(theme.window.back), "{}", theme.name);
                assert_eq!(style.spacing.interact_size.y, theme.metrics.control_height, "{}", theme.name);
                assert!(!style.spacing.scroll.kinetic.rubber_band);
            }
            assert_eq!(ctx.theme() == egui::Theme::Dark, theme.dark);
        }
    }
}
