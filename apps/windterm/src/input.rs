//! Translate local terminal events to terminal input, using the active VT modes.

use crossterm::event::{
    KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use windterm_terminal::{Modes, MouseTracking};

pub enum Input {
    Send(Vec<u8>),
    Disconnect,
    Ignore,
}

fn modifiers(flags: KeyModifiers) -> u8 {
    u8::from(flags.contains(KeyModifiers::SHIFT))
        + 2 * u8::from(flags.contains(KeyModifiers::ALT))
        + 4 * u8::from(flags.contains(KeyModifiers::CONTROL))
}

pub fn key(event: KeyEvent, modes: Modes, telnet: bool) -> Input {
    use KeyCode::*;
    if event.kind == KeyEventKind::Release {
        return Input::Ignore;
    }
    let flags = modifiers(event.modifiers);
    let bytes = match event.code {
        Char(']' | '5') if flags == 4 => return Input::Disconnect,
        Char(ch) => {
            let mut bytes = Vec::new();
            if flags & 2 != 0 {
                bytes.push(27);
            }
            if flags & 4 != 0 && ch.is_ascii() {
                bytes.push(match ch {
                    ' ' | '2' => 0,
                    '3'..='7' => ch as u8 - b'3' + 27,
                    '?' | '8' => 127,
                    _ => ch as u8 & 31,
                });
            } else {
                bytes.extend(ch.encode_utf8(&mut [0; 4]).as_bytes());
            }
            bytes
        }
        Enter if telnet || modes.newline => b"\r\n".to_vec(),
        Enter => vec![13],
        Tab => vec![9],
        BackTab => b"\x1b[Z".to_vec(),
        Backspace => vec![127],
        Esc => vec![27],
        Null => vec![0],
        Up | Down | Left | Right | Home | End | F(1..=4) => {
            let suffix = match event.code {
                Up => b'A',
                Down => b'B',
                Right => b'C',
                Left => b'D',
                Home => b'H',
                End => b'F',
                F(n) => b'P' + n - 1,
                _ => unreachable!(),
            };
            if flags != 0 {
                format!("\x1b[1;{}{}", flags + 1, suffix as char).into_bytes()
            } else {
                let ss3 = modes.application_cursor || matches!(event.code, F(_));
                vec![27, if ss3 { b'O' } else { b'[' }, suffix]
            }
        }
        Insert | Delete | PageUp | PageDown | F(5..=12) => {
            let n = match event.code {
                Insert => 2,
                Delete => 3,
                PageUp => 5,
                PageDown => 6,
                F(n) => [15, 17, 18, 19, 20, 21, 23, 24][usize::from(n - 5)],
                _ => unreachable!(),
            };
            if flags == 0 {
                format!("\x1b[{n}~").into_bytes()
            } else {
                format!("\x1b[{n};{}~", flags + 1).into_bytes()
            }
        }
        _ => return Input::Ignore,
    };
    Input::Send(bytes)
}

pub fn paste(text: &str, modes: Modes) -> Vec<u8> {
    if modes.bracketed_paste {
        let mut bytes = b"\x1b[200~".to_vec();
        // Embedded escapes must not terminate bracketed mode early.
        bytes.extend(text.bytes().filter(|&b| b != 27));
        bytes.extend(b"\x1b[201~");
        bytes
    } else {
        text.as_bytes().to_vec()
    }
}

pub fn mouse(event: MouseEvent, modes: Modes) -> Input {
    use MouseEventKind::*;
    if modes.mouse == MouseTracking::Off {
        return Input::Ignore;
    }
    let button = |b| match b {
        MouseButton::Left => 0,
        MouseButton::Middle => 1,
        MouseButton::Right => 2,
    };
    let code = match event.kind {
        Down(b) => button(b),
        Up(b) => {
            if modes.sgr_mouse {
                button(b)
            } else {
                3
            }
        }
        Drag(b) if modes.mouse != MouseTracking::Press => 32 + button(b),
        Moved if modes.mouse == MouseTracking::Motion => 35,
        ScrollUp => 64,
        ScrollDown => 65,
        ScrollLeft => 66,
        ScrollRight => 67,
        _ => return Input::Ignore,
    } + 4 * modifiers(event.modifiers);
    let (x, y) = (u32::from(event.column) + 1, u32::from(event.row) + 1);
    if modes.sgr_mouse {
        let end = if matches!(event.kind, Up(_)) {
            'm'
        } else {
            'M'
        };
        Input::Send(format!("\x1b[<{code};{x};{y}{end}").into_bytes())
    } else if x <= 223 && y <= 223 {
        Input::Send(vec![27, b'[', b'M', 32 + code, 32 + x as u8, 32 + y as u8])
    } else {
        Input::Ignore
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::KeyCode::*;

    fn bytes(input: Input) -> Vec<u8> {
        match input {
            Input::Send(b) => b,
            _ => panic!("missing input"),
        }
    }

    #[test]
    fn keys_follow_the_active_modes_and_local_disconnect_is_never_sent() {
        let mut modes = Modes::default();
        let plain = KeyModifiers::NONE;
        let ctrl = KeyModifiers::CONTROL;
        assert_eq!(
            bytes(key(KeyEvent::new(Up, plain), modes, false)),
            b"\x1b[A"
        );
        modes.application_cursor = true;
        assert_eq!(
            bytes(key(KeyEvent::new(Up, plain), modes, false)),
            b"\x1bOA"
        );
        assert_eq!(
            bytes(key(KeyEvent::new(Left, ctrl), modes, false)),
            b"\x1b[1;5D"
        );
        assert_eq!(
            bytes(key(KeyEvent::new(Char('c'), ctrl), modes, false)),
            [3]
        );
        assert_eq!(
            bytes(key(KeyEvent::new(Char('界'), plain), modes, false)),
            "界".as_bytes()
        );
        assert_eq!(
            bytes(key(KeyEvent::new(Enter, plain), modes, true)),
            b"\r\n"
        );
        assert!(matches!(
            key(KeyEvent::new(Char(']'), ctrl), modes, false),
            Input::Disconnect
        ));
        let release = KeyEvent::new_with_kind(Char('x'), plain, KeyEventKind::Release);
        assert!(matches!(key(release, modes, false), Input::Ignore));
    }

    #[test]
    fn paste_and_mouse_are_mode_dependent() {
        let mut modes = Modes::default();
        assert_eq!(paste("abc", modes), b"abc");
        modes.bracketed_paste = true;
        assert_eq!(paste("a\x1b[201~b", modes), b"\x1b[200~a[201~b\x1b[201~");
        let mut click = MouseEvent {
            kind: MouseEventKind::Up(MouseButton::Right),
            column: 9,
            row: 7,
            modifiers: KeyModifiers::NONE,
        };
        assert!(matches!(mouse(click, modes), Input::Ignore));
        modes.mouse = MouseTracking::Press;
        assert_eq!(bytes(mouse(click, modes)), [27, 91, 77, 35, 42, 40]);
        click.column = 500;
        assert!(matches!(mouse(click, modes), Input::Ignore));
        modes.sgr_mouse = true;
        assert_eq!(bytes(mouse(click, modes)), b"\x1b[<2;501;8m");
        click.kind = MouseEventKind::Drag(MouseButton::Left);
        assert!(matches!(mouse(click, modes), Input::Ignore));
        modes.mouse = MouseTracking::Drag;
        assert_eq!(bytes(mouse(click, modes)), b"\x1b[<32;501;8M");
    }
}
