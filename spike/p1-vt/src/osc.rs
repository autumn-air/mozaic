use alacritty_terminal::vte::{Parser, Perform};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Signal {
    PromptStart,
    InputStart,
    OutputStart,
    CommandFinished { exit: Option<i32> },
    CommandLine(String),
    Cwd(String),
    AgentPrompt { prompt: String, input: Option<String> },
    AgentAboutNextCommand(String),
    OpenDoc(String),
    Clear,
}

pub struct OscScanner {
    parser: Parser,
}

#[derive(Default)]
struct Collector {
    found: Option<Signal>,
}

impl Perform for Collector {
    fn osc_dispatch(&mut self, params: &[&[u8]], _bell_terminated: bool) {
        self.found = parse(params);
    }
}

impl Default for OscScanner {
    fn default() -> Self {
        Self { parser: Parser::new() }
    }
}

impl OscScanner {
    pub fn push(&mut self, byte: u8) -> Option<Signal> {
        let mut collector = Collector::default();
        self.parser.advance(&mut collector, &[byte]);
        collector.found
    }
}

pub fn parse(params: &[&[u8]]) -> Option<Signal> {
    let (&kind, rest) = params.split_first()?;
    match kind {
        b"133" => parse_semantic_prompt(rest),
        b"633" => match rest.split_first() {
            Some((&b"E", text)) => Some(Signal::CommandLine(unescape(&join(text)))),
            _ => None,
        },
        b"7" => cwd_from_url(&join(rest)).map(Signal::Cwd),
        b"6973" => match rest.split_first() {
            Some((&b"agent", parts)) => Some(Signal::AgentPrompt {
                prompt: unescape(&String::from_utf8_lossy(parts.first()?)),
                input: parts.get(1).map(|input| unescape(&String::from_utf8_lossy(input))),
            }),
            Some((&b"open", path)) => Some(Signal::OpenDoc(unescape(&join(path)))),
            Some((&b"agent-next", question)) => Some(Signal::AgentAboutNextCommand(unescape(&join(question)))),
            Some((&b"clear", _)) => Some(Signal::Clear),
            _ => None,
        },
        _ => None,
    }
}

fn parse_semantic_prompt(rest: &[&[u8]]) -> Option<Signal> {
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

fn join(parts: &[&[u8]]) -> String {
    let joined: Vec<u8> = parts.join(&b';');
    String::from_utf8_lossy(&joined).into_owned()
}

pub fn unescape(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' && bytes.get(i + 1) == Some(&b'x')
            && let Some(byte) = text.get(i + 2..i + 4).and_then(|hex| u8::from_str_radix(hex, 16).ok()) {
                out.push(byte);
                i += 4;
                continue;
            }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn cwd_from_url(url: &str) -> Option<String> {
    let after_scheme = url.strip_prefix("file://")?;
    let path = &after_scheme[after_scheme.find('/')?..];
    Some(percent_decode(path))
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && let Some(byte) = text.get(i + 1..i + 3).and_then(|hex| u8::from_str_radix(hex, 16).ok()) {
                out.push(byte);
                i += 3;
                continue;
            }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scan(input: &[u8]) -> Vec<Signal> {
        let mut scanner = OscScanner::default();
        input.iter().filter_map(|&b| scanner.push(b)).collect()
    }

    #[test]
    fn reads_semantic_prompt_marks_with_either_terminator() {
        let signals = scan(b"\x1b]133;A\x07mz % \x1b]133;B\x1b\\out\x1b]133;D;130\x07");
        assert_eq!(
            signals,
            vec![
                Signal::PromptStart,
                Signal::InputStart,
                Signal::CommandFinished { exit: Some(130) }
            ]
        );
    }

    #[test]
    fn command_line_keeps_escaped_semicolons_backslashes_and_newlines() {
        let signals = scan(b"\x1b]633;E;echo a\\x3b echo \\x5cn\\x0aecho b\x07");
        assert_eq!(signals, vec![Signal::CommandLine("echo a; echo \\n\necho b".into())]);
    }

    #[test]
    fn cwd_drops_the_host_and_decodes_percent_escapes() {
        let signals = scan(b"\x1b]7;file://mac.local/Users/me/My%20Repo\x07");
        assert_eq!(signals, vec![Signal::Cwd("/Users/me/My Repo".into())]);
    }

    #[test]
    fn mozaic_agent_prompts_keep_their_text() {
        assert_eq!(scan(b"\x1b]6973;agent;what\\x3b is up?\x07"), vec![Signal::AgentPrompt { prompt: "what; is up?".into(), input: None }]);
        assert_eq!(
            scan(b"\x1b]6973;agent;why?;line 1\\x0aline\\x3b 2\\x1b[0m\x07"),
            vec![Signal::AgentPrompt { prompt: "why?".into(), input: Some("line 1\nline; 2\u{1b}[0m".into()) }]
        );
    }

    #[test]
    fn mozaic_open_requests_keep_their_path() {
        assert_eq!(scan(b"\x1b]6973;open;/Users/me/My Notes/a\x3bb.md\x07"), vec![Signal::OpenDoc("/Users/me/My Notes/a;b.md".into())]);
    }

    #[test]
    fn mozaic_agent_next_keeps_its_question() {
        assert_eq!(scan(b"\x1b]6973;agent-next;why\x3b really?\x07"), vec![Signal::AgentAboutNextCommand("why; really?".into())]);
    }

    #[test]
    fn mozaic_clear_is_a_signal() {
        assert_eq!(scan(b"\x1b]6973;clear\x07"), vec![Signal::Clear]);
    }

    #[test]
    fn finished_without_exit_code_is_still_a_finish() {
        assert_eq!(scan(b"\x1b]133;D\x07"), vec![Signal::CommandFinished { exit: None }]);
    }

    #[test]
    fn unrelated_osc_sequences_are_ignored() {
        assert!(scan(b"\x1b]0;window title\x07\x1b]8;;https://x.y\x07").is_empty());
    }
}
