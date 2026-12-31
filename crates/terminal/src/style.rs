//! Terminal colors stay symbolic until a renderer applies its current theme.

use vte::Params;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Color {
    #[default]
    Default,
    Indexed(u8),
    Rgb(Rgb),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Style {
    pub foreground: Color,
    pub background: Color,
    pub bold: bool,
    pub dim: bool,
    pub italic: bool,
    pub underline: bool,
    pub blink: bool,
    pub inverse: bool,
    pub hidden: bool,
    pub strikethrough: bool,
}

impl Style {
    pub(crate) fn sgr(&mut self, params: &Params) {
        let mut args = params.iter();
        while let Some(group) = args.next() {
            let code = group[0];
            match code {
                0 => *self = Self::default(),
                1 => self.bold = true,
                2 => self.dim = true,
                3 => self.italic = true,
                4 => self.underline = group.get(1) != Some(&0),
                5 | 6 => self.blink = true,
                7 => self.inverse = true,
                8 => self.hidden = true,
                9 => self.strikethrough = true,
                22 => {
                    self.bold = false;
                    self.dim = false;
                }
                23 => self.italic = false,
                24 => self.underline = false,
                25 => self.blink = false,
                27 => self.inverse = false,
                28 => self.hidden = false,
                29 => self.strikethrough = false,
                30..=37 => self.foreground = Color::Indexed((code - 30) as u8),
                90..=97 => self.foreground = Color::Indexed((code - 90 + 8) as u8),
                39 => self.foreground = Color::Default,
                40..=47 => self.background = Color::Indexed((code - 40) as u8),
                100..=107 => self.background = Color::Indexed((code - 100 + 8) as u8),
                49 => self.background = Color::Default,
                38 | 48 | 58 => {
                    // Consume all color components, including unsupported underline color.
                    let color = if group.len() > 1 {
                        match &group[1..] {
                            [5, index] => u8::try_from(*index).ok().map(Color::Indexed),
                            [2, r, g, b] | [2, 0, r, g, b] => rgb(*r, *g, *b),
                            _ => None,
                        }
                    } else {
                        let mut next = || args.next().map(|part| part[0]);
                        match next() {
                            Some(5) => next()
                                .and_then(|n| u8::try_from(n).ok())
                                .map(Color::Indexed),
                            Some(2) => match (next(), next(), next()) {
                                (Some(r), Some(g), Some(b)) => rgb(r, g, b),
                                _ => None,
                            },
                            _ => None,
                        }
                    };
                    if let Some(value) = color {
                        match code {
                            38 => self.foreground = value,
                            48 => self.background = value,
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

fn rgb(r: u16, g: u16, b: u16) -> Option<Color> {
    Some(Color::Rgb(Rgb(
        r.try_into().ok()?,
        g.try_into().ok()?,
        b.try_into().ok()?,
    )))
}
