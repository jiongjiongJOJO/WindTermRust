//! Resolve logical cell colors at render time, so changing themes needs no replay.

use serde::{Deserialize, Serialize};
use windterm_terminal::{Color, Rgb, Style};

use crate::ConfigError;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Theme {
    pub foreground: Rgb,
    pub background: Rgb,
    pub cursor: Rgb,
    pub palette: [Rgb; 16],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResolvedColors {
    pub foreground: Rgb,
    pub background: Rgb,
}

impl Theme {
    pub const NIGHT: Self = Self {
        foreground: Rgb(219, 230, 243),
        background: Rgb(18, 25, 38),
        cursor: Rgb(118, 231, 213),
        palette: [
            Rgb(28, 36, 51),
            Rgb(240, 113, 117),
            Rgb(132, 207, 146),
            Rgb(232, 188, 108),
            Rgb(113, 168, 249),
            Rgb(191, 142, 234),
            Rgb(89, 199, 205),
            Rgb(199, 209, 225),
            Rgb(104, 123, 149),
            Rgb(255, 156, 152),
            Rgb(168, 233, 173),
            Rgb(255, 220, 148),
            Rgb(155, 199, 255),
            Rgb(221, 181, 255),
            Rgb(143, 239, 237),
            Rgb(248, 251, 255),
        ],
    };
    pub const DAY: Self = Self {
        foreground: Rgb(32, 46, 61),
        background: Rgb(247, 249, 252),
        cursor: Rgb(11, 112, 118),
        palette: [
            Rgb(25, 35, 45),
            Rgb(175, 47, 51),
            Rgb(24, 111, 51),
            Rgb(137, 91, 2),
            Rgb(32, 88, 161),
            Rgb(114, 64, 157),
            Rgb(0, 105, 117),
            Rgb(157, 169, 183),
            Rgb(82, 98, 116),
            Rgb(202, 58, 60),
            Rgb(32, 137, 71),
            Rgb(163, 113, 16),
            Rgb(48, 110, 199),
            Rgb(147, 79, 191),
            Rgb(4, 131, 146),
            Rgb(234, 240, 247),
        ],
    };

    pub fn indexed(&self, index: u8) -> Rgb {
        match index {
            0..=15 => self.palette[index as usize],
            16..=231 => {
                let steps = [0, 95, 135, 175, 215, 255];
                let n = (index - 16) as usize;
                Rgb(steps[n / 36], steps[n / 6 % 6], steps[n % 6])
            }
            232..=255 => {
                let level = 8 + 10 * (index - 232);
                Rgb(level, level, level)
            }
        }
    }

    fn resolve_color(&self, color: Color, fallback: Rgb) -> Rgb {
        match color {
            Color::Default => fallback,
            Color::Indexed(i) => self.indexed(i),
            Color::Rgb(value) => value,
        }
    }

    pub fn resolve(&self, style: Style) -> ResolvedColors {
        let mut foreground = self.resolve_color(style.foreground, self.foreground);
        let mut background = self.resolve_color(style.background, self.background);
        if style.inverse {
            std::mem::swap(&mut foreground, &mut background);
        }
        if style.hidden {
            foreground = background;
        }
        ResolvedColors {
            foreground,
            background,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Base {
    #[default]
    Night,
    Day,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct ThemeSpec {
    base: Base,
    foreground: Option<String>,
    background: Option<String>,
    cursor: Option<String>,
    palette: Option<[String; 16]>,
}

impl ThemeSpec {
    pub(crate) fn build(&self) -> Result<Theme, ConfigError> {
        let mut theme = match self.base {
            Base::Night => Theme::NIGHT,
            Base::Day => Theme::DAY,
        };
        for (value, dest) in [
            (&self.foreground, &mut theme.foreground),
            (&self.background, &mut theme.background),
            (&self.cursor, &mut theme.cursor),
        ] {
            if let Some(s) = value {
                *dest = parse_rgb(s)?;
            }
        }
        if let Some(palette) = &self.palette {
            for (dest, s) in theme.palette.iter_mut().zip(palette) {
                *dest = parse_rgb(s)?;
            }
        }
        Ok(theme)
    }
}

fn parse_rgb(value: &str) -> Result<Rgb, ConfigError> {
    let digits = value.strip_prefix('#').ok_or(ConfigError::InvalidTheme)?;
    if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(ConfigError::InvalidTheme);
    }
    let component = |start| {
        u8::from_str_radix(&digits[start..start + 2], 16).map_err(|_| ConfigError::InvalidTheme)
    };
    Ok(Rgb(component(0)?, component(2)?, component(4)?))
}
