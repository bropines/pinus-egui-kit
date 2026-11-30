//! The system material behind a window, and the fills drawn over it.

use crate::Color;

/// A system material behind a window. This is only the request:
/// `pinus-egui-kit-platform` applies it, and reports where the system has
/// no such material.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(rename_all = "lowercase"))]
pub enum Backdrop {
    /// An ordinary opaque window.
    #[default]
    None,
    /// Windows 11 Mica: the desktop wallpaper, heavily blurred and tinted,
    /// for long-lived windows. On macOS the window-background material.
    Mica,
    /// Mica Alt, the stronger tint WinUI uses behind tabbed windows.
    #[cfg_attr(feature = "serde", serde(alias = "mica_alt", alias = "mica-alt"))]
    MicaAlt,
    /// Acrylic: what is behind the window, blurred and tinted, as WinUI
    /// draws flyouts. On macOS the popover material.
    Acrylic,
    /// A plain blur of what is behind the window, with no tint of its own.
    Blur,
}

impl Backdrop {
    pub const ALL: [Backdrop; 5] =
        [Backdrop::None, Backdrop::Mica, Backdrop::MicaAlt, Backdrop::Acrylic, Backdrop::Blur];

    /// The name used in settings files.
    pub fn as_str(self) -> &'static str {
        match self {
            Backdrop::None => "none",
            Backdrop::Mica => "mica",
            Backdrop::MicaAlt => "micaalt",
            Backdrop::Acrylic => "acrylic",
            Backdrop::Blur => "blur",
        }
    }

    /// Whether any material is asked for at all.
    pub fn is_some(self) -> bool {
        self != Backdrop::None
    }

    /// Whether the system tints the material itself (Mica, Acrylic). A plain
    /// blur shows the colours behind the window unchanged, so the window's
    /// own fill has to supply the contrast.
    pub fn is_tinted(self) -> bool {
        matches!(self, Backdrop::Mica | Backdrop::MicaAlt | Backdrop::Acrylic)
    }
}

impl std::fmt::Display for Backdrop {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::str::FromStr for Backdrop {
    type Err = String;

    /// Lenient: case, spaces, `-` and `_` are ignored (`"Mica Alt"`).
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let key: String = s.trim().to_ascii_lowercase().chars().filter(|c| !matches!(c, '_' | '-' | ' ')).collect();
        Backdrop::ALL
            .into_iter()
            .find(|b| b.as_str() == key)
            .ok_or_else(|| format!("unknown backdrop {s:?} (none, mica, micaalt, acrylic, blur)"))
    }
}

/// The fill for a surface whose ordinary colour is `base`, with `kind`
/// behind the window: `own` when the theme gives a colour for that, else
/// `base` with its alpha scaled by `factor`. A plain blur has no tint of its
/// own, so there the fill keeps at least `untinted_min` (0.0 to 1.0) of
/// `base`'s opacity. Without a backdrop it is `base`.
pub fn backdrop_fill(base: Color, own: Option<Color>, factor: f32, untinted_min: f32, kind: Backdrop) -> Color {
    if !kind.is_some() {
        return base;
    }
    let scaled = |alpha: f32| base.with_alpha((base.a as f32 * alpha.clamp(0.0, 1.0)).round() as u8);
    let fill = own.unwrap_or_else(|| scaled(factor));
    if kind.is_tinted() {
        return fill;
    }
    let floor = untinted_min.clamp(0.0, 1.0);
    if (fill.a as f32) < base.a as f32 * floor {
        scaled(floor)
    } else {
        fill
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_parse_leniently() {
        for b in Backdrop::ALL {
            assert_eq!(b.to_string().parse(), Ok(b));
        }
        assert_eq!("Mica Alt".parse(), Ok(Backdrop::MicaAlt));
        assert!("glass".parse::<Backdrop>().is_err());
    }

    #[test]
    fn fills_are_translucent_only_with_a_backdrop() {
        let base = Color::grey(0x20);
        assert_eq!(backdrop_fill(base, Some(Color::TRANSPARENT), 0.5, 0.6, Backdrop::None), base);
        assert_eq!(
            backdrop_fill(base, Some(Color::TRANSPARENT), 0.5, 0.6, Backdrop::Mica),
            Color::TRANSPARENT,
            "the theme's own colour"
        );
        assert_eq!(backdrop_fill(base, None, 0.4, 0.6, Backdrop::Acrylic), base.with_alpha(102));
        assert_eq!(backdrop_fill(base, None, 0.4, 0.6, Backdrop::Blur), base.with_alpha(153), "the floor");
    }

    #[cfg(feature = "serde")]
    #[test]
    fn settings_files_spell_it_in_lower_case() {
        assert_eq!(serde_json::to_string(&Backdrop::MicaAlt).unwrap(), "\"micaalt\"");
        for s in ["\"micaalt\"", "\"mica_alt\"", "\"mica-alt\""] {
            assert_eq!(serde_json::from_str::<Backdrop>(s).unwrap(), Backdrop::MicaAlt);
        }
    }
}
