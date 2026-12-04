use crate::{Key, Mode, Mods, MouseMode, encode_key};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Left,
    Middle,
    Right,
    WheelUp,
    WheelDown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Press(Button),
    Release(Button),
    Motion { held: Option<Button> },
}

pub fn encode_mouse(
    action: Action,
    column: usize,
    line: usize,
    mods: Mods,
    mode: Mode,
) -> Option<Vec<u8>> {
    if let Some(key) = scrolled_key(action, mode) {
        return Some(encode_key(key, Mods::NONE, mode));
    }
    if !reports(action, mode.mouse) {
        return None;
    }
    let code = button_code(action) + modifier_bits(mods);
    let (x, y) = (column + 1, line + 1);
    if mode.sgr_mouse {
        let suffix = if matches!(action, Action::Release(_)) {
            'm'
        } else {
            'M'
        };
        Some(format!("\x1b[<{};{};{}{}", code, x, y, suffix).into_bytes())
    } else {
        let legacy_code = if matches!(action, Action::Release(_)) {
            3 + modifier_bits(mods)
        } else {
            code
        };
        let clamp = |v: usize| (32 + v.min(223)) as u8;
        Some(vec![0x1b, b'[', b'M', 32 + legacy_code, clamp(x), clamp(y)])
    }
}

fn scrolled_key(action: Action, mode: Mode) -> Option<Key> {
    if mode.mouse != MouseMode::Off || !mode.alt_screen || !mode.alternate_scroll {
        return None;
    }
    match action {
        Action::Press(Button::WheelUp) => Some(Key::Up),
        Action::Press(Button::WheelDown) => Some(Key::Down),
        _ => None,
    }
}

fn reports(action: Action, mouse: MouseMode) -> bool {
    match action {
        Action::Press(_) | Action::Release(_) => mouse != MouseMode::Off,
        Action::Motion { held: None } => mouse == MouseMode::Motion,
        Action::Motion { held: Some(_) } => matches!(mouse, MouseMode::Drag | MouseMode::Motion),
    }
}

fn button_code(action: Action) -> u8 {
    let button = |b: Button| match b {
        Button::Left => 0,
        Button::Middle => 1,
        Button::Right => 2,
        Button::WheelUp => 64,
        Button::WheelDown => 65,
    };
    match action {
        Action::Press(b) | Action::Release(b) => button(b),
        Action::Motion { held: Some(b) } => 32 + button(b),
        Action::Motion { held: None } => 35,
    }
}

fn modifier_bits(mods: Mods) -> u8 {
    4 * mods.shift as u8 + 8 * mods.alt as u8 + 16 * mods.ctrl as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sgr(mouse: MouseMode) -> Mode {
        Mode {
            mouse,
            sgr_mouse: true,
            ..Mode::default()
        }
    }

    #[test]
    fn nothing_is_reported_unless_the_app_asked_for_mouse_events() {
        let off = Mode {
            sgr_mouse: true,
            ..Mode::default()
        };
        assert_eq!(
            encode_mouse(Action::Press(Button::Left), 0, 0, Mods::NONE, off),
            None
        );
    }

    #[test]
    fn sgr_press_and_release_are_one_based() {
        let clicks = sgr(MouseMode::Clicks);
        assert_eq!(
            encode_mouse(Action::Press(Button::Left), 4, 9, Mods::NONE, clicks).unwrap(),
            b"\x1b[<0;5;10M"
        );
        assert_eq!(
            encode_mouse(Action::Release(Button::Left), 4, 9, Mods::NONE, clicks).unwrap(),
            b"\x1b[<0;5;10m"
        );
    }

    #[test]
    fn sgr_wheel_and_modifiers() {
        assert_eq!(
            encode_mouse(
                Action::Press(Button::WheelDown),
                0,
                0,
                Mods::CTRL,
                sgr(MouseMode::Clicks)
            )
            .unwrap(),
            b"\x1b[<81;1;1M"
        );
    }

    #[test]
    fn motion_needs_the_matching_mode() {
        let drag = Action::Motion {
            held: Some(Button::Left),
        };
        assert_eq!(
            encode_mouse(drag, 1, 1, Mods::NONE, sgr(MouseMode::Clicks)),
            None
        );
        assert_eq!(
            encode_mouse(drag, 1, 1, Mods::NONE, sgr(MouseMode::Drag)).unwrap(),
            b"\x1b[<32;2;2M"
        );
        assert_eq!(
            encode_mouse(
                Action::Motion { held: None },
                1,
                1,
                Mods::NONE,
                sgr(MouseMode::Drag)
            ),
            None
        );
    }

    #[test]
    fn legacy_encoding_offsets_by_32_and_clamps() {
        let clicks = Mode {
            mouse: MouseMode::Clicks,
            ..Mode::default()
        };
        let bytes = encode_mouse(Action::Press(Button::Right), 500, 0, Mods::NONE, clicks).unwrap();
        assert_eq!(bytes, [0x1b, b'[', b'M', 34, 255, 33]);
        let release =
            encode_mouse(Action::Release(Button::Right), 0, 0, Mods::NONE, clicks).unwrap();
        assert_eq!(release, [0x1b, b'[', b'M', 35, 33, 33]);
    }

    #[test]
    fn the_wheel_is_arrow_keys_in_a_full_screen_app_that_doesnt_take_the_mouse() {
        let less = Mode {
            alt_screen: true,
            alternate_scroll: true,
            ..Mode::default()
        };
        let up = Action::Press(Button::WheelUp);
        assert_eq!(encode_mouse(up, 3, 3, Mods::NONE, less).unwrap(), b"\x1b[A");
        let vim = Mode {
            app_cursor: true,
            ..less
        };
        assert_eq!(
            encode_mouse(Action::Press(Button::WheelDown), 3, 3, Mods::NONE, vim).unwrap(),
            b"\x1bOB"
        );
        let primary = Mode {
            alt_screen: false,
            ..less
        };
        assert_eq!(encode_mouse(up, 3, 3, Mods::NONE, primary), None);
        let asked = Mode {
            mouse: MouseMode::Clicks,
            sgr_mouse: true,
            ..less
        };
        assert_eq!(
            encode_mouse(up, 3, 3, Mods::NONE, asked).unwrap(),
            b"\x1b[<64;4;4M"
        );
    }
}
