use crate::Mode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Enter,
    Tab,
    Backspace,
    Escape,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
    Insert,
    Delete,
    F(u8),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mods {
    pub shift: bool,
    pub alt: bool,
    pub ctrl: bool,
}

impl Mods {
    pub const NONE: Mods = Mods {
        shift: false,
        alt: false,
        ctrl: false,
    };
    pub const CTRL: Mods = Mods {
        shift: false,
        alt: false,
        ctrl: true,
    };
    pub const SHIFT: Mods = Mods {
        shift: true,
        alt: false,
        ctrl: false,
    };
    pub const ALT: Mods = Mods {
        shift: false,
        alt: true,
        ctrl: false,
    };

    fn any(self) -> bool {
        self.shift || self.alt || self.ctrl
    }

    fn xterm_param(self) -> u8 {
        1 + self.shift as u8 + 2 * self.alt as u8 + 4 * self.ctrl as u8
    }
}

pub fn encode_key(key: Key, mods: Mods, mode: Mode) -> Vec<u8> {
    match key {
        Key::Char(c) => encode_char(c, mods),
        Key::Enter if mode.line_feed_new_line => alt_prefixed(b"\r\n", mods),
        Key::Enter => alt_prefixed(b"\r", mods),
        Key::Tab if mods.shift => b"\x1b[Z".to_vec(),
        Key::Tab => alt_prefixed(b"\t", mods),
        Key::Backspace if mods.ctrl => alt_prefixed(b"\x08", mods),
        Key::Backspace => alt_prefixed(b"\x7f", mods),
        Key::Escape => alt_prefixed(b"\x1b", mods),
        Key::Up => cursor_key(b'A', mods, mode),
        Key::Down => cursor_key(b'B', mods, mode),
        Key::Right => cursor_key(b'C', mods, mode),
        Key::Left => cursor_key(b'D', mods, mode),
        Key::Home => cursor_key(b'H', mods, mode),
        Key::End => cursor_key(b'F', mods, mode),
        Key::Insert => tilde_key(2, mods),
        Key::Delete => tilde_key(3, mods),
        Key::PageUp => tilde_key(5, mods),
        Key::PageDown => tilde_key(6, mods),
        Key::F(n @ 1..=4) => ss3_function_key(b"PQRS"[n as usize - 1], mods),
        Key::F(n) => match function_key_code(n) {
            Some(code) => tilde_key(code, mods),
            None => Vec::new(),
        },
    }
}

fn encode_char(c: char, mods: Mods) -> Vec<u8> {
    if mods.ctrl
        && let Some(byte) = control_byte(c)
    {
        return alt_prefixed(&[byte], mods);
    }
    let mut buf = [0u8; 4];
    alt_prefixed(c.encode_utf8(&mut buf).as_bytes(), mods)
}

fn control_byte(c: char) -> Option<u8> {
    match c {
        'a'..='z' => Some(c as u8 - b'a' + 1),
        'A'..='Z' => Some(c as u8 - b'A' + 1),
        '@' | ' ' | '2' => Some(0),
        '[' | '3' => Some(0x1b),
        '\\' | '4' => Some(0x1c),
        ']' | '5' => Some(0x1d),
        '^' | '6' => Some(0x1e),
        '_' | '-' | '7' => Some(0x1f),
        '?' | '8' => Some(0x7f),
        _ => None,
    }
}

fn alt_prefixed(bytes: &[u8], mods: Mods) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len() + 1);
    if mods.alt {
        out.push(0x1b);
    }
    out.extend_from_slice(bytes);
    out
}

fn cursor_key(final_byte: u8, mods: Mods, mode: Mode) -> Vec<u8> {
    if mods.any() {
        format!("\x1b[1;{}{}", mods.xterm_param(), final_byte as char).into_bytes()
    } else if mode.app_cursor {
        vec![0x1b, b'O', final_byte]
    } else {
        vec![0x1b, b'[', final_byte]
    }
}

fn ss3_function_key(final_byte: u8, mods: Mods) -> Vec<u8> {
    if mods.any() {
        format!("\x1b[1;{}{}", mods.xterm_param(), final_byte as char).into_bytes()
    } else {
        vec![0x1b, b'O', final_byte]
    }
}

fn tilde_key(code: u8, mods: Mods) -> Vec<u8> {
    if mods.any() {
        format!("\x1b[{};{}~", code, mods.xterm_param()).into_bytes()
    } else {
        format!("\x1b[{}~", code).into_bytes()
    }
}

fn function_key_code(n: u8) -> Option<u8> {
    match n {
        5 => Some(15),
        6 => Some(17),
        7 => Some(18),
        8 => Some(19),
        9 => Some(20),
        10 => Some(21),
        11 => Some(23),
        12 => Some(24),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const APP_CURSOR: Mode = Mode {
        app_cursor: true,
        ..PLAIN
    };
    const PLAIN: Mode = Mode {
        app_cursor: false,
        line_feed_new_line: false,
        mouse: crate::MouseMode::Off,
        sgr_mouse: false,
        alt_screen: false,
        alternate_scroll: false,
        show_cursor: true,
        bracketed_paste: false,
    };

    fn plain(key: Key) -> Vec<u8> {
        encode_key(key, Mods::NONE, PLAIN)
    }

    #[test]
    fn printable_characters_are_utf8() {
        assert_eq!(plain(Key::Char('a')), b"a");
        assert_eq!(plain(Key::Char('é')), "é".as_bytes());
    }

    #[test]
    fn ctrl_letters_are_c0_controls() {
        assert_eq!(encode_key(Key::Char('c'), Mods::CTRL, PLAIN), [0x03]);
        assert_eq!(encode_key(Key::Char('D'), Mods::CTRL, PLAIN), [0x04]);
        assert_eq!(encode_key(Key::Char(' '), Mods::CTRL, PLAIN), [0x00]);
    }

    #[test]
    fn alt_prefixes_escape() {
        assert_eq!(encode_key(Key::Char('b'), Mods::ALT, PLAIN), b"\x1bb");
    }

    #[test]
    fn arrows_follow_application_cursor_mode() {
        assert_eq!(plain(Key::Left), b"\x1b[D");
        assert_eq!(encode_key(Key::Left, Mods::NONE, APP_CURSOR), b"\x1bOD");
    }

    #[test]
    fn modified_arrows_use_the_xterm_parameter_in_either_mode() {
        let ctrl_shift = Mods {
            shift: true,
            alt: false,
            ctrl: true,
        };
        assert_eq!(encode_key(Key::Right, ctrl_shift, APP_CURSOR), b"\x1b[1;6C");
    }

    #[test]
    fn enter_follows_newline_mode() {
        assert_eq!(plain(Key::Enter), b"\r");
        let newline = Mode {
            line_feed_new_line: true,
            ..PLAIN
        };
        assert_eq!(encode_key(Key::Enter, Mods::NONE, newline), b"\r\n");
    }

    #[test]
    fn editing_and_function_keys() {
        assert_eq!(plain(Key::Backspace), [0x7f]);
        assert_eq!(encode_key(Key::Tab, Mods::SHIFT, PLAIN), b"\x1b[Z");
        assert_eq!(plain(Key::Delete), b"\x1b[3~");
        assert_eq!(encode_key(Key::PageUp, Mods::CTRL, PLAIN), b"\x1b[5;5~");
        assert_eq!(plain(Key::F(1)), b"\x1bOP");
        assert_eq!(plain(Key::F(5)), b"\x1b[15~");
        assert_eq!(encode_key(Key::F(12), Mods::SHIFT, PLAIN), b"\x1b[24;2~");
    }
}
