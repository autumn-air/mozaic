use alacritty_terminal::vte::{Params, Parser, Perform};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Signal {
    PromptStart,
    InputStart,
    OutputStart,
    CommandFinished {
        exit: Option<i32>,
    },
    CommandLine(String),
    Cwd(String),
    InputWanted(String),
    Input {
        prefix: String,
        text: String,
    },
    Piped {
        prefix: String,
        command: String,
        text: String,
    },
    Clear,
    EmptyInput(bool),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Seen {
    Signal(Signal),
    SyncBegin,
    SyncEnd,
}

#[derive(Default)]
pub(crate) struct PreParser {
    parser: Parser,
    token: Option<Vec<u8>>,
}

struct Collector<'a> {
    seen: Option<Seen>,
    token: Option<&'a [u8]>,
}

const SYNCHRONIZED_UPDATE: u16 = 2026;

impl Perform for Collector<'_> {
    fn osc_dispatch(&mut self, params: &[&[u8]], _bell_terminated: bool) {
        self.seen = parse_signed_osc(params, self.token).map(Seen::Signal);
    }

    fn csi_dispatch(&mut self, params: &Params, intermediates: &[u8], _ignore: bool, action: char) {
        let synchronized = intermediates == b"?"
            && params
                .iter()
                .any(|param| param.first() == Some(&SYNCHRONIZED_UPDATE));
        self.seen = match action {
            'h' if synchronized => Some(Seen::SyncBegin),
            'l' if synchronized => Some(Seen::SyncEnd),
            _ => None,
        };
    }
}

impl PreParser {
    pub(crate) fn signed(token: &str) -> Self {
        PreParser {
            parser: Parser::default(),
            token: Some(token.as_bytes().to_vec()),
        }
    }

    pub(crate) fn push(&mut self, byte: u8) -> Option<Seen> {
        let mut collector = Collector {
            seen: None,
            token: self.token.as_deref(),
        };
        self.parser.advance(&mut collector, &[byte]);
        collector.seen
    }
}

pub fn parse_osc(params: &[&[u8]]) -> Option<Signal> {
    parse_signed_osc(params, None)
}

pub fn parse_signed_osc(params: &[&[u8]], token: Option<&[u8]>) -> Option<Signal> {
    let (&kind, rest) = params.split_first()?;
    let rest = match token {
        Some(token) => match rest.split_first() {
            Some((&signed, rest)) if signed == token => rest,
            _ => return None,
        },
        None => rest,
    };
    match kind {
        b"133" => semantic_prompt(rest),
        b"633" => match rest.split_first() {
            Some((&b"E", text)) => Some(Signal::CommandLine(unescape(&join(text)))),
            _ => None,
        },
        b"7" => cwd_from_url(&join(rest)).map(Signal::Cwd),
        b"6973" => match rest.split_first() {
            Some((&b"input-wanted", prefix)) => Some(Signal::InputWanted(unescape(&join(prefix)))),
            Some((&b"input", fields)) => {
                let (prefix, text) = fields.split_first()?;
                Some(Signal::Input {
                    prefix: field(prefix),
                    text: unescape(&join(text)),
                })
            }
            Some((&b"piped", fields)) => {
                let (prefix, rest) = fields.split_first()?;
                let (command, text) = rest.split_first()?;
                Some(Signal::Piped {
                    prefix: field(prefix),
                    command: field(command),
                    text: unescape(&join(text)),
                })
            }
            Some((&b"clear", _)) => Some(Signal::Clear),
            Some((&b"empty-input", fields)) => Some(Signal::EmptyInput(matches!(fields, [b"1"]))),
            _ => None,
        },
        _ => None,
    }
}

fn semantic_prompt(rest: &[&[u8]]) -> Option<Signal> {
    match rest.first().copied()? {
        b"A" => Some(Signal::PromptStart),
        b"B" => Some(Signal::InputStart),
        b"C" => Some(Signal::OutputStart),
        b"D" => {
            let exit = rest
                .get(1)
                .and_then(|code| std::str::from_utf8(code).ok())
                .and_then(|code| code.parse().ok());
            Some(Signal::CommandFinished { exit })
        }
        _ => None,
    }
}

fn field(part: &[u8]) -> String {
    unescape(&String::from_utf8_lossy(part))
}

fn join(parts: &[&[u8]]) -> String {
    String::from_utf8_lossy(&parts.join(&b';')).into_owned()
}

fn unescape(text: &str) -> String {
    decode_escapes(text, b'\\', |rest| {
        let hex = rest.strip_prefix('x')?.get(..2)?;
        Some((u8::from_str_radix(hex, 16).ok()?, 4))
    })
}

fn cwd_from_url(url: &str) -> Option<String> {
    let after_scheme = url.strip_prefix("file://")?;
    let path = &after_scheme[after_scheme.find('/')?..];
    Some(decode_escapes(path, b'%', |rest| {
        Some((u8::from_str_radix(rest.get(..2)?, 16).ok()?, 3))
    }))
}

fn decode_escapes(text: &str, marker: u8, escape: impl Fn(&str) -> Option<(u8, usize)>) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == marker
            && let Some((byte, width)) = text.get(at + 1..).and_then(&escape)
        {
            out.push(byte);
            at += width;
            continue;
        }
        out.push(bytes[at]);
        at += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scan(input: &[u8]) -> Vec<Signal> {
        let mut parser = PreParser::default();
        input
            .iter()
            .filter_map(|&byte| match parser.push(byte) {
                Some(Seen::Signal(signal)) => Some(signal),
                _ => None,
            })
            .collect()
    }

    fn scan_signed(input: &[u8]) -> Vec<Signal> {
        let mut parser = PreParser::signed("k3y");
        input
            .iter()
            .filter_map(|&byte| match parser.push(byte) {
                Some(Seen::Signal(signal)) => Some(signal),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_signed_terminal_takes_only_codes_that_carry_its_token() {
        assert_eq!(
            scan_signed(
                b"\x1b]133;k3y;A\x07\x1b]7;k3y;file://mac.local/Users/me\x07\x1b]633;k3y;E;ls\x07\x1b]6973;k3y;clear\x07\x1b]6973;k3y;input;@;hi\x07"
            ),
            [
                Signal::PromptStart,
                Signal::Cwd("/Users/me".into()),
                Signal::CommandLine("ls".into()),
                Signal::Clear,
                Signal::Input {
                    prefix: "@".into(),
                    text: "hi".into()
                },
            ]
        );
    }

    #[test]
    fn a_signed_terminal_drops_codes_with_no_token_or_another() {
        assert!(
            scan_signed(
                b"\x1b]133;A\x07\x1b]7;file://evil/tmp\x07\x1b]6973;clear\x07\x1b]6973;input;@;hi\x07\x1b]6973;nope;clear\x07\x1b]133;k3\x07\x1b]133;k3yy;A\x07"
            )
            .is_empty()
        );
    }

    #[test]
    fn a_terminal_with_no_token_still_takes_codes_without_one() {
        assert_eq!(scan(b"\x1b]133;A\x07"), [Signal::PromptStart]);
    }

    #[test]
    fn synchronized_updates_begin_and_end() {
        let mut parser = PreParser::default();
        let seen: Vec<Seen> = b"\x1b[?2026h\x1b[?25l\x1b[?2026l"
            .iter()
            .filter_map(|&byte| parser.push(byte))
            .collect();
        assert_eq!(seen, [Seen::SyncBegin, Seen::SyncEnd]);
    }

    #[test]
    fn semantic_prompt_marks_end_with_either_terminator() {
        assert_eq!(
            scan(b"\x1b]133;A\x07mz % \x1b]133;B\x1b\\out\x1b]133;D;130\x07"),
            [
                Signal::PromptStart,
                Signal::InputStart,
                Signal::CommandFinished { exit: Some(130) }
            ]
        );
    }

    #[test]
    fn a_command_line_keeps_escaped_semicolons_backslashes_and_newlines() {
        assert_eq!(
            scan(b"\x1b]633;E;echo a\\x3b echo \\x5cn\\x0aecho b\x07"),
            [Signal::CommandLine("echo a; echo \\n\necho b".into())]
        );
    }

    #[test]
    fn a_cwd_drops_the_host_and_decodes_percent_escapes() {
        assert_eq!(
            scan(b"\x1b]7;file://mac.local/Users/me/My%20Repo\x07"),
            [Signal::Cwd("/Users/me/My Repo".into())]
        );
    }

    #[test]
    fn a_finish_without_an_exit_code_is_still_a_finish() {
        assert_eq!(
            scan(b"\x1b]133;D\x07"),
            [Signal::CommandFinished { exit: None }]
        );
    }

    #[test]
    fn unrelated_osc_sequences_are_ignored() {
        assert!(scan(b"\x1b]0;window title\x07\x1b]8;;https://x.y\x07").is_empty());
    }

    #[test]
    fn the_shell_says_when_input_starts_for_a_prefix_and_sends_what_follows_it() {
        assert_eq!(
            scan(b"\x1b]6973;input-wanted;@\x07\x1b]6973;input;@;why\\x3b and how\\x0anow?\x07"),
            [
                Signal::InputWanted("@".into()),
                Signal::Input {
                    prefix: "@".into(),
                    text: "why; and how\nnow?".into(),
                }
            ]
        );
        assert_eq!(
            scan(b"\x1b]6973;input;\\x3b;hi\x07"),
            [Signal::Input {
                prefix: ";".into(),
                text: "hi".into(),
            }]
        );
    }

    #[test]
    fn the_shell_says_which_command_to_pipe_to_a_prefix_and_what_to_say() {
        assert_eq!(
            scan(b"\x1b]6973;piped;@;make\\x3b make test;why\\x3b and how?\x07"),
            [Signal::Piped {
                prefix: "@".into(),
                command: "make; make test".into(),
                text: "why; and how?".into(),
            }]
        );
        assert_eq!(
            scan(b"\x1b]6973;piped;@;ls;\x07"),
            [Signal::Piped {
                prefix: "@".into(),
                command: "ls".into(),
                text: String::new(),
            }]
        );
    }

    #[test]
    fn the_shell_says_when_it_was_cleared() {
        assert_eq!(scan(b"\x1b]6973;clear\x07"), [Signal::Clear]);
    }

    #[test]
    fn the_shell_says_whether_its_input_is_empty() {
        assert_eq!(
            scan(b"\x1b]6973;empty-input;1\x07\x1b]6973;empty-input;0\x07"),
            [Signal::EmptyInput(true), Signal::EmptyInput(false)]
        );
    }
}
