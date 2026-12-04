use alacritty_terminal::term::TermMode;

use crate::keys::Mods;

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

pub fn encode(action: Action, column: usize, line: usize, mods: Mods, mode: TermMode) -> Option<Vec<u8>> {
    if !mode.intersects(TermMode::MOUSE_MODE) || !reports(action, mode) {
        return None;
    }
    let code = button_code(action) + modifier_bits(mods);
    let (x, y) = (column + 1, line + 1);
    if mode.contains(TermMode::SGR_MOUSE) {
        let suffix = if matches!(action, Action::Release(_)) { 'm' } else { 'M' };
        Some(format!("\x1b[<{};{};{}{}", code, x, y, suffix).into_bytes())
    } else {
        let legacy_code = if matches!(action, Action::Release(_)) { 3 + modifier_bits(mods) } else { code };
        let clamp = |v: usize| (32 + v.min(223)) as u8;
        Some(vec![0x1b, b'[', b'M', 32 + legacy_code, clamp(x), clamp(y)])
    }
}

fn reports(action: Action, mode: TermMode) -> bool {
    match action {
        Action::Press(_) | Action::Release(_) => true,
        Action::Motion { held: None } => mode.contains(TermMode::MOUSE_MOTION),
        Action::Motion { held: Some(_) } => mode.intersects(TermMode::MOUSE_MOTION | TermMode::MOUSE_DRAG),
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

    const SGR_CLICKS: TermMode = TermMode::MOUSE_REPORT_CLICK.union(TermMode::SGR_MOUSE);

    #[test]
    fn nothing_is_reported_unless_the_app_asked_for_mouse_events() {
        assert_eq!(encode(Action::Press(Button::Left), 0, 0, Mods::NONE, TermMode::SGR_MOUSE), None);
    }

    #[test]
    fn sgr_press_and_release_are_one_based() {
        assert_eq!(encode(Action::Press(Button::Left), 4, 9, Mods::NONE, SGR_CLICKS).unwrap(), b"\x1b[<0;5;10M");
        assert_eq!(encode(Action::Release(Button::Left), 4, 9, Mods::NONE, SGR_CLICKS).unwrap(), b"\x1b[<0;5;10m");
    }

    #[test]
    fn sgr_wheel_and_modifiers() {
        assert_eq!(encode(Action::Press(Button::WheelDown), 0, 0, Mods::CTRL, SGR_CLICKS).unwrap(), b"\x1b[<81;1;1M");
    }

    #[test]
    fn motion_needs_the_matching_mode() {
        let drag = Action::Motion { held: Some(Button::Left) };
        assert_eq!(encode(drag, 1, 1, Mods::NONE, SGR_CLICKS), None);
        let with_drag = SGR_CLICKS | TermMode::MOUSE_DRAG;
        assert_eq!(encode(drag, 1, 1, Mods::NONE, with_drag).unwrap(), b"\x1b[<32;2;2M");
        assert_eq!(encode(Action::Motion { held: None }, 1, 1, Mods::NONE, with_drag), None);
    }

    #[test]
    fn legacy_encoding_offsets_by_32_and_clamps() {
        let bytes = encode(Action::Press(Button::Right), 500, 0, Mods::NONE, TermMode::MOUSE_REPORT_CLICK).unwrap();
        assert_eq!(bytes, [0x1b, b'[', b'M', 34, 255, 33]);
        let release = encode(Action::Release(Button::Right), 0, 0, Mods::NONE, TermMode::MOUSE_REPORT_CLICK).unwrap();
        assert_eq!(release, [0x1b, b'[', b'M', 35, 33, 33]);
    }
}
