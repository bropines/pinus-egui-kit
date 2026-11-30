//! [`Theme`]: every colour and size the interface draws with.

use crate::{backdrop_fill, Backdrop, Color, MIN_GLYPH_CONTRAST};

/// A complete theme. [`crate::presets`] has the systems' own looks; an
/// application may change any field, or build one from its own theme format.
#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    pub name: String,
    /// Whether the toolkit should start from its dark or light defaults for
    /// anything the theme does not cover.
    pub dark: bool,

    pub window: WindowColors,
    pub button: States<ButtonColors>,
    pub edit: States<EditColors>,
    /// The caption buttons: minimise, maximise, close.
    pub caption_button: States<GlyphColors>,
    /// Toolbar icons.
    pub icon: States<GlyphColors>,
    /// Menus, popovers and other flyouts. The back is opaque: other
    /// colours are mixed from it while a backdrop makes the window's clear.
    pub overlay: OverlayColors,

    /// The accent: selection, focus ring, primary buttons, filled tracks.
    /// With [`Theme::accent_system`] this is the fallback for a system that
    /// has no accent colour.
    pub accent: Color,
    /// Follow the system accent: [`Theme::resolve_system_accent`] does it.
    pub accent_system: bool,
    /// Text drawn on top of the accent.
    pub accent_text: Color,
    pub link: Color,
    pub selection: Color,
    pub error: Color,
    pub warning: Color,
    pub success: Color,

    pub metrics: Metrics,
    pub fonts: Fonts,
    /// How see-through the window's own fills are while a system backdrop
    /// is behind it.
    pub backdrop: BackdropFills,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WindowColors {
    /// The window body.
    pub back: Color,
    pub text: Color,
    /// Hints, captions and disabled labels.
    pub text_disabled: Color,
    pub border: Color,
    /// The title bar and its text, when they differ from the body's.
    pub caption: Option<Color>,
    pub caption_text: Option<Color>,
    /// The area inside the frame: panes, cards, lists.
    pub client_back: Color,
    /// Rules and the outlines of groups.
    pub separator: Color,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ButtonColors {
    pub back: Color,
    pub border: Color,
    pub text: Color,
}

/// A text field.
#[derive(Debug, Clone, PartialEq)]
pub struct EditColors {
    pub back: Color,
    pub border: Color,
    pub text: Color,
}

/// A monochrome glyph: an icon or a caption button.
#[derive(Debug, Clone, PartialEq)]
pub struct GlyphColors {
    pub main: Color,
    /// A plate behind the glyph, for hover and pressed states.
    pub back: Option<Color>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OverlayColors {
    pub back: Color,
    pub text: Color,
    pub border: Color,
}

/// One style per interaction state. A state left out falls back to
/// `normal` (pressed and focused to `hover` first).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default, bound(deserialize = "T: serde::Deserialize<'de> + Default + Clone")))]
pub struct States<T> {
    pub normal: T,
    pub hover: Option<T>,
    pub pressed: Option<T>,
    pub disabled: Option<T>,
    pub focused: Option<T>,
}

impl<T> States<T> {
    pub fn same(style: T) -> Self {
        Self { normal: style, hover: None, pressed: None, disabled: None, focused: None }
    }

    pub fn get(&self, state: WidgetState) -> &T {
        let pick = match state {
            WidgetState::Normal => None,
            WidgetState::Hover => self.hover.as_ref(),
            WidgetState::Pressed => self.pressed.as_ref().or(self.hover.as_ref()),
            WidgetState::Disabled => self.disabled.as_ref(),
            WidgetState::Focused => self.focused.as_ref().or(self.hover.as_ref()),
        };
        pick.unwrap_or(&self.normal)
    }

    /// The same states with every style converted.
    pub fn map<U>(&self, f: impl Fn(&T) -> U) -> States<U> {
        States {
            normal: f(&self.normal),
            hover: self.hover.as_ref().map(&f),
            pressed: self.pressed.as_ref().map(&f),
            disabled: self.disabled.as_ref().map(&f),
            focused: self.focused.as_ref().map(&f),
        }
    }

    fn all_mut(&mut self) -> impl Iterator<Item = &mut T> {
        let others = [&mut self.hover, &mut self.pressed, &mut self.disabled, &mut self.focused];
        std::iter::once(&mut self.normal).chain(others.into_iter().flatten())
    }
}

impl<T: Default> Default for States<T> {
    fn default() -> Self {
        Self::same(T::default())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidgetState {
    Normal,
    Hover,
    Pressed,
    Disabled,
    Focused,
}

/// Sizes in logical pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct Metrics {
    pub button_radius: f32,
    pub window_radius: f32,
    /// Corner radius of menus, drop-down lists and tooltips; `0` uses
    /// `button_radius`.
    pub overlay_radius: f32,
    /// Space between widgets.
    pub spacing: f32,
    /// Padding inside buttons and fields.
    pub padding: f32,
    pub border_width: f32,
    pub icon_size: f32,
    /// Height of buttons, combo boxes and text fields; `0` derives it from
    /// the font size.
    pub control_height: f32,
    /// The drawing conventions beyond the numbers above.
    pub controls: ControlStyle,
}

/// How controls are shaped, beyond what the colours and sizes say.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(rename_all = "snake_case"))]
pub enum ControlStyle {
    /// The classic look: widgets grow a little under the pointer, scroll
    /// bars are always there, sizes follow the font.
    #[default]
    Classic,
    /// WinUI 3 (Fluent 2): controls keep their size in every state, thin
    /// scroll bars that widen under the pointer, 20 px check boxes, a 4 px
    /// slider track filled with the accent, flyout shadows, the type ramp
    /// (caption 12, body 14, subtitle 20 at a 14 px body).
    Fluent,
    /// macOS (AppKit, Apple's Human Interface Guidelines): controls keep
    /// their size, overlay scroll bars, 14 pt check boxes, an accent-filled
    /// slider track, soft menu shadows, the system accent as it is (not a
    /// lighter shade), a 13 pt body.
    Mac,
    /// KDE's Breeze: controls keep their size, outlined frames, a 6 px
    /// slider groove filled with the accent, solid scroll bars, the system
    /// accent as it is.
    Breeze,
    /// GNOME's Adwaita (libadwaita): flat filled controls, a 10 px slider
    /// trough filled with the accent, overlay scroll bars, wide soft
    /// shadows, the system accent as it is.
    Adwaita,
}

impl ControlStyle {
    /// The accent fill and the link colour this style takes from the
    /// system's accent. WinUI fills with a lighter or darker shade of it;
    /// the others use the colour the user picked as it is.
    pub fn accent_shades(self, accent: &SystemAccent, dark: bool) -> (Color, Color) {
        let towards = if dark { Color::WHITE } else { Color::BLACK };
        match self {
            ControlStyle::Classic | ControlStyle::Fluent => (accent.fill(dark), accent.text(dark)),
            ControlStyle::Mac => (accent.base, accent.base.lerp(towards, if dark { 0.25 } else { 0.1 })),
            ControlStyle::Breeze | ControlStyle::Adwaita => {
                (accent.base, accent.base.lerp(towards, if dark { 0.4 } else { 0.25 }))
            }
        }
    }

    /// White or black, for text on an accent fill. KDE and GNOME put white
    /// on every accent they offer, so there black takes over only where
    /// white would be hard to see; elsewhere the better contrast wins.
    pub fn text_on_accent(self, accent: Color) -> Color {
        let (white, black) = (accent.contrast(Color::WHITE), accent.contrast(Color::BLACK));
        let white_reads = match self {
            ControlStyle::Breeze | ControlStyle::Adwaita => white >= 2.4,
            _ => white >= black,
        };
        if white_reads {
            Color::WHITE
        } else {
            Color::BLACK
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Fonts {
    /// The UI face. Empty for the toolkit default.
    pub family: String,
    /// Faces to try when `family` is not installed, in order.
    pub fallbacks: Vec<String>,
    /// Body text size, in points; the body is drawn at `size * 1.33` pixels.
    pub size: f32,
}

/// The fills a window uses while a system backdrop shows through it.
///
/// A material only shows where the window draws nothing, or something
/// translucent, so with a backdrop active each surface is drawn with less
/// alpha than usual: in the colour given here, alpha included, or, where
/// there is none, its ordinary colour with the alpha scaled by the factor.
/// See [`backdrop_fill`].
#[derive(Debug, Clone, PartialEq)]
pub struct BackdropFills {
    pub window: Option<Color>,
    pub client: Option<Color>,
    pub edit: Option<Color>,
    pub overlay: Option<Color>,
    pub window_alpha: f32,
    pub client_alpha: f32,
    pub edit_alpha: f32,
    pub overlay_alpha: f32,
    /// Opacity floor, 0.0 to 1.0, under an untinted blur.
    pub untinted_min: f32,
}

impl Default for BackdropFills {
    fn default() -> Self {
        Self {
            window: None,
            client: None,
            edit: None,
            overlay: None,
            // The body vanishes so the material is the background, as WinUI
            // draws on Mica; panes and fields keep enough fill to read as
            // layers on top of it.
            window_alpha: 0.0,
            client_alpha: 0.4,
            edit_alpha: 0.7,
            overlay_alpha: 0.35,
            untinted_min: 0.6,
        }
    }
}

/// A surface [`Theme::backdrop_fill`] knows how to fill.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Surface {
    Window,
    Client,
    Edit,
    Overlay,
}

/// The system accent colour and its shades, as Windows publishes them
/// (`AccentPalette`): three lighter, the base, three darker. WinUI fills
/// accent controls with `light2` on dark themes and `dark1` on light ones,
/// and colours accent text with `light3` / `dark2`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SystemAccent {
    pub base: Color,
    pub light1: Color,
    pub light2: Color,
    pub light3: Color,
    pub dark1: Color,
    pub dark2: Color,
    pub dark3: Color,
}

/// The default Windows 11 blue accent palette.
pub const WINDOWS_BLUE: SystemAccent = SystemAccent {
    base: Color::rgb(0x00, 0x78, 0xd4),
    light1: Color::rgb(0x00, 0x91, 0xf8),
    light2: Color::rgb(0x4c, 0xc2, 0xff),
    light3: Color::rgb(0x99, 0xeb, 0xff),
    dark1: Color::rgb(0x00, 0x67, 0xc0),
    dark2: Color::rgb(0x00, 0x3e, 0x92),
    dark3: Color::rgb(0x00, 0x1a, 0x68),
};

impl SystemAccent {
    /// Shades derived from the base alone, for systems that publish only
    /// one colour (macOS, the Linux desktops). Close to, not equal to, the
    /// Windows palette.
    pub fn from_base(base: Color) -> Self {
        let base = base.with_alpha(255);
        Self {
            base,
            light1: base.lerp(Color::WHITE, 0.25),
            light2: base.lerp(Color::WHITE, 0.45),
            light3: base.lerp(Color::WHITE, 0.65),
            dark1: base.lerp(Color::BLACK, 0.15),
            dark2: base.lerp(Color::BLACK, 0.35),
            dark3: base.lerp(Color::BLACK, 0.55),
        }
    }

    /// The shade WinUI fills accent controls with on a dark or light theme.
    pub fn fill(&self, dark: bool) -> Color {
        if dark {
            self.light2
        } else {
            self.dark1
        }
    }

    /// The shade for accent-coloured text (links).
    pub fn text(&self, dark: bool) -> Color {
        if dark {
            self.light3
        } else {
            self.dark2
        }
    }
}

impl Theme {
    /// Put the system accent in place of the theme's own, if the theme
    /// follows it ([`Theme::accent_system`]) and the system has one;
    /// otherwise leave the theme alone.
    ///
    /// Every colour written as the theme's accent (whatever its alpha: a
    /// focus border, a frame) takes the new accent, every one written as
    /// its link colour the new link, and the selection takes the base
    /// colour at the selection's alpha. [`ControlStyle::accent_shades`]
    /// says which shades those are.
    pub fn resolve_system_accent(&mut self, system: Option<&SystemAccent>) {
        let Some(sys) = system.filter(|_| self.accent_system) else { return };
        let controls = self.metrics.controls;
        let (old_accent, old_link) = (self.accent.with_alpha(255), self.link.with_alpha(255));
        let (accent, link) = controls.accent_shades(sys, self.dark);
        self.for_each_color(&mut |c| {
            let opaque = c.with_alpha(255);
            if opaque == old_accent {
                *c = accent.with_alpha(c.a);
            } else if opaque == old_link {
                *c = link.with_alpha(c.a);
            }
        });
        self.accent = accent;
        self.link = link;
        self.selection = sys.base.with_alpha(self.selection.a);
        self.accent_text = controls.text_on_accent(accent);
    }

    /// Visit every colour but the accent's own slots, which
    /// [`Theme::resolve_system_accent`] sets itself.
    fn for_each_color(&mut self, f: &mut dyn FnMut(&mut Color)) {
        let w = &mut self.window;
        for c in [&mut w.back, &mut w.text, &mut w.text_disabled, &mut w.border, &mut w.client_back, &mut w.separator] {
            f(c);
        }
        let b = &mut self.backdrop;
        let fills = [&mut b.window, &mut b.client, &mut b.edit, &mut b.overlay];
        for c in [&mut w.caption, &mut w.caption_text].into_iter().chain(fills).flatten() {
            f(c);
        }
        for b in self.button.all_mut() {
            [&mut b.back, &mut b.border, &mut b.text].into_iter().for_each(&mut *f);
        }
        for e in self.edit.all_mut() {
            [&mut e.back, &mut e.border, &mut e.text].into_iter().for_each(&mut *f);
        }
        for g in self.caption_button.all_mut().chain(self.icon.all_mut()) {
            f(&mut g.main);
            g.back.iter_mut().for_each(&mut *f);
        }
        let o = &mut self.overlay;
        for c in [&mut o.back, &mut o.text, &mut o.border, &mut self.error, &mut self.warning, &mut self.success] {
            f(c);
        }
    }

    /// The fill for `surface` with the backdrop `kind` behind the window;
    /// with [`Backdrop::None`], the surface's ordinary colour.
    pub fn backdrop_fill(&self, surface: Surface, kind: Backdrop) -> Color {
        let b = &self.backdrop;
        let (base, own, factor) = match surface {
            Surface::Window => (self.window.back, b.window, b.window_alpha),
            Surface::Client => (self.window.client_back, b.client, b.client_alpha),
            Surface::Edit => (self.edit.normal.back, b.edit, b.edit_alpha),
            Surface::Overlay => (self.overlay.back, b.overlay, b.overlay_alpha),
        };
        backdrop_fill(base, own, factor, b.untinted_min, kind)
    }

    /// Replace the window's fills with the ones to draw over `kind`
    /// ([`Theme::backdrop_fill`] for the body, panes and fields). Take the
    /// opaque colour for menus (`window.back`) before this.
    pub fn apply_backdrop(&mut self, kind: Backdrop) {
        let fill = |s| self.backdrop_fill(s, kind);
        let (window, client, edit) = (fill(Surface::Window), fill(Surface::Client), fill(Surface::Edit));
        self.window.back = window;
        self.window.client_back = client;
        self.edit.normal.back = edit;
    }

    /// The accent ("primary") button for a dialog's default action, derived
    /// from the accent so it follows a system accent too.
    pub fn primary_button(&self, state: WidgetState) -> ButtonColors {
        let accent = self.accent.with_alpha(255);
        let flat = |back: Color, text: Color| ButtonColors { back, border: back, text };
        // Mixed from a colour that stays opaque: the window's may be clear.
        let base = self.overlay.back;
        match state {
            WidgetState::Normal | WidgetState::Focused => flat(accent, self.accent_text),
            WidgetState::Hover => flat(accent.lerp(base, 0.1), self.accent_text),
            WidgetState::Pressed => flat(accent.lerp(base, 0.2), self.accent_text.lerp(accent, 0.2)),
            WidgetState::Disabled => self.button.get(WidgetState::Disabled).clone(),
        }
    }

    /// The colour for `strong` text on the body: a pressed button's, unless
    /// it cannot be read there.
    pub fn strong_text(&self) -> Color {
        let pressed = self.button.get(WidgetState::Pressed).text;
        if pressed.contrast(self.window.back) < MIN_GLYPH_CONTRAST {
            self.window.text
        } else {
            pressed
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Preset;

    #[test]
    fn missing_states_fall_back_to_normal_and_pressed_to_hover() {
        let s = States { hover: Some(2), ..States::same(1) };
        assert_eq!(*s.get(WidgetState::Pressed), 2);
        assert_eq!(*s.get(WidgetState::Focused), 2);
        assert_eq!(*s.get(WidgetState::Disabled), 1);
        assert_eq!(s.map(|n| n * 10).hover, Some(20));
    }

    #[test]
    fn the_system_accent_reaches_every_slot_written_as_the_accent() {
        let red = SystemAccent::from_base(Color::rgb(0xc0, 0x20, 0x30));
        for preset in Preset::ALL {
            for dark in [false, true] {
                let mut t = preset.theme(dark);
                let (old, alpha) = (t.accent, t.selection.a);
                t.resolve_system_accent(Some(&red));
                let (fill, link) = t.metrics.controls.accent_shades(&red, dark);
                assert_eq!((t.accent, t.link), (fill, link), "{}", t.name);
                assert_eq!(t.edit.focused.as_ref().unwrap().border.with_alpha(255), fill, "{}", t.name);
                assert_eq!(t.selection, red.base.with_alpha(alpha));
                t.for_each_color(&mut |c| assert_ne!(c.with_alpha(255), old.with_alpha(255)));
            }
        }
    }

    #[test]
    fn a_theme_with_its_own_accent_keeps_it() {
        let red = SystemAccent::from_base(Color::rgb(0xc0, 0x20, 0x30));
        let mut t = Preset::Fluent.theme(true);
        t.accent_system = false;
        let before = t.clone();
        t.resolve_system_accent(Some(&red));
        assert_eq!(t, before);
        t.accent_system = true;
        let before = t.clone();
        t.resolve_system_accent(None);
        assert_eq!(t, before);
    }

    #[test]
    fn only_fluent_fills_with_a_shade_of_the_accent() {
        let a = WINDOWS_BLUE;
        assert_eq!(ControlStyle::Fluent.accent_shades(&a, true).0, a.light2);
        assert_eq!(ControlStyle::Fluent.accent_shades(&a, false).0, a.dark1);
        for style in [ControlStyle::Mac, ControlStyle::Breeze, ControlStyle::Adwaita] {
            assert_eq!(style.accent_shades(&a, true).0, a.base);
        }
        // Breeze blue and Adwaita blue carry white text, as on the desktops.
        assert_eq!(ControlStyle::Breeze.text_on_accent(Color::rgb(0x3d, 0xae, 0xe9)), Color::WHITE);
        assert_eq!(ControlStyle::Adwaita.text_on_accent(Color::rgb(0x35, 0x84, 0xe4)), Color::WHITE);
        assert_eq!(ControlStyle::Adwaita.text_on_accent(Color::rgb(0xff, 0xf0, 0x80)), Color::BLACK);
    }

    #[test]
    fn a_backdrop_clears_the_body_and_keeps_the_text() {
        let mut t = Preset::Fluent.theme(true);
        let text = t.window.text;
        t.apply_backdrop(Backdrop::Mica);
        assert_eq!(t.window.back.a, 0);
        assert_eq!(t.window.text, text);
        assert_eq!(t.primary_button(WidgetState::Hover).back.a, 255);
    }
}
