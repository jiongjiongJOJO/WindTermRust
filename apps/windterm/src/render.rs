use std::io::{self, Write};

use windterm_config::Theme;
use windterm_terminal::{CellWidth, CursorShape, Rgb, Terminal};

pub fn text(out: &mut impl Write, term: &Terminal) -> io::Result<()> {
    let mut blank = 0;
    for row in term.screen().rows() {
        let line = row.text();
        if line.is_empty() {
            blank += 1;
        } else {
            for _ in 0..blank {
                writeln!(out)?;
            }
            writeln!(out, "{line}")?;
            blank = 0;
        }
    }
    Ok(())
}

fn css(Rgb(r, g, b): Rgb) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// Each glyph occupies one or two grid tracks, independent of font fallback.
pub fn html(out: &mut impl Write, term: &Terminal, theme: &Theme) -> io::Result<()> {
    let screen = term.screen();
    let pos = screen.cursor();
    writeln!(
        out,
        "<!doctype html><meta charset=utf-8><title>WindTermRust</title>"
    )?;
    write!(out, "<style>body{{background:{};color:{}}}
main{{display:grid;font:16px/1.35 monospace;white-space:pre;grid-template-columns:repeat({},1ch);grid-auto-rows:1.35em}}
span{{overflow:hidden}}</style><main>", css(theme.background), css(theme.foreground), screen.columns())?;
    for (y, line) in screen.rows().iter().enumerate() {
        for (x, cell) in line.cells().iter().enumerate() {
            if cell.width == CellWidth::Continuation {
                continue;
            }
            let wide = cell.width == CellWidth::Wide;
            let style = cell.style;
            let colors = theme.resolve(style);
            write!(out, "<span style=\"")?;
            if wide {
                write!(out, "grid-column:span 2;")?;
            }
            if colors.foreground != theme.foreground {
                write!(out, "color:{};", css(colors.foreground))?;
            }
            if colors.background != theme.background {
                write!(out, "background:{};", css(colors.background))?;
            }
            if style.bold {
                write!(out, "font-weight:bold;")?;
            }
            if style.dim {
                write!(out, "opacity:0.65;")?;
            }
            if style.italic {
                write!(out, "font-style:italic;")?;
            }
            if style.underline || style.strikethrough {
                write!(out, "text-decoration:")?;
                if style.underline {
                    write!(out, " underline")?;
                }
                if style.strikethrough {
                    write!(out, " line-through")?;
                }
                write!(out, ";")?;
            }
            if term.modes().cursor_visible
                && y == pos.row
                && (x == pos.column || wide && x + 1 == pos.column)
            {
                let inset = match term.modes().cursor_shape {
                    CursorShape::Block => "0 0 0 1px",
                    CursorShape::Underline => "0 -2px",
                    CursorShape::Bar => "2px 0",
                };
                write!(out, "box-shadow:inset {inset} {};", css(theme.cursor))?;
            }
            write!(out, "\">")?;
            for ch in cell.visible_text().chars() {
                match ch {
                    '&' => write!(out, "&amp;")?,
                    '<' => write!(out, "&lt;")?,
                    '>' => write!(out, "&gt;")?,
                    _ => write!(out, "{ch}")?,
                }
            }
            write!(out, "</span>")?;
        }
    }
    writeln!(out, "</main>")
}
