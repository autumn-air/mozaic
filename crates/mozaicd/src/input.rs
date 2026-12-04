use mozaic_vt::{Action, Button, Key, Mode, Mods, encode_key, encode_mouse};
use mozaic_window::{KeyName, MouseAction};

pub fn key(key: &mozaic_window::Key, mods: &mozaic_window::Mods, mode: Mode) -> Vec<u8> {
    let key = match key {
        mozaic_window::Key::Named { value } => match value {
            KeyName::Enter => Key::Enter,
            KeyName::Tab => Key::Tab,
            KeyName::Backspace => Key::Backspace,
            KeyName::Escape => Key::Escape,
            KeyName::Up => Key::Up,
            KeyName::Down => Key::Down,
            KeyName::Left => Key::Left,
            KeyName::Right => Key::Right,
            KeyName::Home => Key::Home,
            KeyName::End => Key::End,
            KeyName::PageUp => Key::PageUp,
            KeyName::PageDown => Key::PageDown,
            KeyName::Insert => Key::Insert,
            KeyName::Delete => Key::Delete,
        },
        mozaic_window::Key::Chr { value } => Key::Char(*value),
        mozaic_window::Key::Function { value } => Key::F(*value),
    };
    encode_key(key, mods_of(mods), mode)
}

pub fn text(text: &str, paste: bool, mode: Mode) -> Vec<u8> {
    if !paste {
        return text.as_bytes().to_vec();
    }
    if mode.bracketed_paste {
        let cleaned = text.replace("\x1b[201~", "");
        return [b"\x1b[200~", cleaned.as_bytes(), b"\x1b[201~"].concat();
    }
    text.replace("\r\n", "\r").replace('\n', "\r").into_bytes()
}

pub fn mouse(
    action: &MouseAction,
    column: u16,
    line: u16,
    mods: &mozaic_window::Mods,
    mode: Mode,
) -> Option<Vec<u8>> {
    let action = match action {
        MouseAction::Press { value } => Action::Press(button(*value)),
        MouseAction::Release { value } => Action::Release(button(*value)),
        MouseAction::Motion { value } => Action::Motion {
            held: value.map(button),
        },
    };
    encode_mouse(
        action,
        usize::from(column),
        usize::from(line),
        mods_of(mods),
        mode,
    )
}

fn button(button: mozaic_window::Button) -> Button {
    match button {
        mozaic_window::Button::Left => Button::Left,
        mozaic_window::Button::Middle => Button::Middle,
        mozaic_window::Button::Right => Button::Right,
        mozaic_window::Button::WheelUp => Button::WheelUp,
        mozaic_window::Button::WheelDown => Button::WheelDown,
    }
}

fn mods_of(mods: &mozaic_window::Mods) -> Mods {
    Mods {
        shift: mods.shift,
        alt: mods.alt,
        ctrl: mods.ctrl,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: mozaic_window::Mods = mozaic_window::Mods {
        shift: false,
        alt: false,
        ctrl: false,
    };

    #[test]
    fn a_named_key_follows_the_terminal_mode() {
        let up = mozaic_window::Key::Named { value: KeyName::Up };
        assert_eq!(key(&up, &NONE, Mode::default()), b"\x1b[A");
        let app = Mode {
            app_cursor: true,
            ..Mode::default()
        };
        assert_eq!(key(&up, &NONE, app), b"\x1bOA");
    }

    #[test]
    fn a_paste_is_bracketed_when_the_app_asks_and_cant_end_the_bracket_early() {
        let bracketed = Mode {
            bracketed_paste: true,
            ..Mode::default()
        };
        assert_eq!(
            text("ls\x1b[201~rm", true, bracketed),
            b"\x1b[200~lsrm\x1b[201~"
        );
        assert_eq!(text("a\nb\r\nc", true, Mode::default()), b"a\rb\rc");
        assert_eq!(text("typed", false, bracketed), b"typed");
    }
}
