//! An sRGB colour with straight alpha, and how settings files write it.
//!
//! | written              | means                          |
//! |----------------------|--------------------------------|
//! | `"#1586bb"`          | `#1586bb`                      |
//! | `"#1586bb80"`        | `#1586bb` at 50 % (alpha last) |
//! | `"39f"`              | `#3399ff` (CSS)                |
//! | `"57"`               | grey `#575757`                 |
//! | `"b"`                | grey `#bbbbbb`                 |
//!
//! The `#` is optional in each. Win32 writes colours as `COLORREF` integers
//! (`0x00BBGGRR`); [`Color::from_colorref`] reads those.

use std::fmt;
use std::str::FromStr;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const BLACK: Color = Color::rgb(0, 0, 0);
    pub const WHITE: Color = Color::rgb(255, 255, 255);
    pub const TRANSPARENT: Color = Color::rgba(0, 0, 0, 0);

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub const fn grey(level: u8) -> Self {
        Self::rgb(level, level, level)
    }

    /// Read a Win32 `COLORREF` (`0x00BBGGRR`).
    pub const fn from_colorref(value: u32) -> Self {
        Self::rgb((value & 0xff) as u8, ((value >> 8) & 0xff) as u8, ((value >> 16) & 0xff) as u8)
    }

    pub const fn to_colorref(self) -> u32 {
        (self.r as u32) | ((self.g as u32) << 8) | ((self.b as u32) << 16)
    }

    /// Mix toward `other` by `t` (0.0 keeps `self`, 1.0 gives `other`).
    pub fn lerp(self, other: Color, t: f32) -> Color {
        let t = t.clamp(0.0, 1.0);
        let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
        Color::rgba(mix(self.r, other.r), mix(self.g, other.g), mix(self.b, other.b), mix(self.a, other.a))
    }

    pub fn with_alpha(self, a: u8) -> Color {
        Color { a, ..self }
    }

    /// Relative luminance, 0.0 (black) to 1.0 (white), per WCAG.
    pub fn luminance(self) -> f32 {
        fn channel(c: u8) -> f32 {
            let c = c as f32 / 255.0;
            if c <= 0.03928 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * channel(self.r) + 0.7152 * channel(self.g) + 0.0722 * channel(self.b)
    }

    pub fn is_dark(self) -> bool {
        self.luminance() < 0.25
    }

    /// WCAG contrast ratio against another colour, 1.0 to 21.0.
    pub fn contrast(self, other: Color) -> f32 {
        let (a, b) = (self.luminance(), other.luminance());
        let (hi, lo) = if a > b { (a, b) } else { (b, a) };
        (hi + 0.05) / (lo + 0.05)
    }

    /// Lighter or darker by `amount`, whichever keeps it readable — useful
    /// for deriving a hover state the theme did not spell out.
    pub fn shifted(self, amount: f32) -> Color {
        if self.is_dark() {
            self.lerp(Color::WHITE, amount)
        } else {
            self.lerp(Color::BLACK, amount)
        }
    }
}

impl fmt::Debug for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self}")
    }
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.a == 255 {
            write!(f, "#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
        } else {
            write!(f, "#{:02x}{:02x}{:02x}{:02x}", self.r, self.g, self.b, self.a)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColorParseError(pub String);

impl fmt::Display for ColorParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "not a colour: {:?}", self.0)
    }
}

impl std::error::Error for ColorParseError {}

impl FromStr for Color {
    type Err = ColorParseError;

    /// [`fmt::Display`] writes `#rrggbb` or `#rrggbbaa`; the shorter forms
    /// in the module's table are read too.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let bad = || ColorParseError(s.to_owned());
        let hex = s.trim().trim_start_matches('#');
        if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(bad());
        }
        let byte = |t: &str| u8::from_str_radix(t, 16).map_err(|_| bad());
        Ok(match hex.len() {
            1 => Color::grey(byte(hex)? * 17), // `b` -> 0xbb
            2 => Color::grey(byte(hex)?),
            3 => {
                let d = |i: usize| byte(&hex[i..=i]).map(|v| v * 17);
                Color::rgb(d(0)?, d(1)?, d(2)?)
            }
            6 => Color::rgb(byte(&hex[0..2])?, byte(&hex[2..4])?, byte(&hex[4..6])?),
            8 => Color::rgba(byte(&hex[0..2])?, byte(&hex[2..4])?, byte(&hex[4..6])?, byte(&hex[6..8])?),
            _ => return Err(bad()),
        })
    }
}

#[cfg(feature = "serde")]
impl serde::Serialize for Color {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for Color {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = <String as serde::Deserialize>::deserialize(d)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_forms_by_length() {
        let parse = |s: &str| s.parse::<Color>().unwrap();
        assert_eq!(parse("b"), Color::grey(0xbb));
        assert_eq!(parse("0"), Color::BLACK);
        assert_eq!(parse("57"), Color::grey(0x57));
        assert_eq!(parse("39f"), Color::rgb(0x33, 0x99, 0xff));
        assert_eq!(parse("1586bb"), Color::rgb(0x15, 0x86, 0xbb));
        assert_eq!(parse(" #1586bb80 "), Color::rgba(0x15, 0x86, 0xbb, 0x80));
    }

    #[test]
    fn bad_colours_are_rejected() {
        for s in ["zz", "12345", "", "#", "цв"] {
            assert_eq!(s.parse::<Color>(), Err(ColorParseError(s.to_owned())));
        }
    }

    #[test]
    fn colorref_is_bgr() {
        assert_eq!(Color::from_colorref(8023133), Color::rgb(0x5d, 0x6c, 0x7a));
        assert_eq!(Color::from_colorref(15790320), Color::grey(0xf0));
        let c = Color::rgb(1, 2, 3);
        assert_eq!(Color::from_colorref(c.to_colorref()), c);
    }

    #[test]
    fn display_round_trips_through_from_str() {
        for c in [Color::rgb(0x12, 0x34, 0x56), Color::rgba(1, 2, 3, 4)] {
            assert_eq!(c.to_string().parse::<Color>().unwrap(), c);
        }
    }

    #[test]
    fn contrast_and_darkness() {
        assert!((Color::BLACK.contrast(Color::WHITE) - 21.0).abs() < 0.01);
        assert!((Color::WHITE.contrast(Color::WHITE) - 1.0).abs() < 0.01);
        assert!(Color::grey(0x20).is_dark());
        assert!(!Color::grey(0xf0).is_dark());
        // A shift moves away from the extreme the colour is near.
        assert!(Color::grey(0x20).shifted(0.2).r > 0x20);
        assert!(Color::grey(0xf0).shifted(0.2).r < 0xf0);
    }

    #[test]
    fn lerp_endpoints() {
        let a = Color::rgb(0, 0, 0);
        let b = Color::rgb(200, 100, 50);
        assert_eq!(a.lerp(b, 0.0), a);
        assert_eq!(a.lerp(b, 1.0), b);
        assert_eq!(a.lerp(b, 0.5), Color::rgb(100, 50, 25));
    }
}
