use mozaic_ui::{Block, Code};

#[derive(Default)]
struct Reading {
    blocks: Vec<Block>,
    docs: Vec<String>,
    uses: Vec<String>,
    item: Vec<String>,
    open: i32,
    inside: bool,
}

fn opened(line: &str) -> i32 {
    let opening = line.matches('{').count();
    let closing = line.matches('}').count();
    i32::try_from(opening).unwrap_or(0) - i32::try_from(closing).unwrap_or(0)
}

fn dedented(lines: &[String]) -> String {
    let indent = lines
        .iter()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.len() - line.trim_start().len())
        .min()
        .unwrap_or(0);
    lines
        .iter()
        .map(|line| line.get(indent..).unwrap_or("").trim_end())
        .collect::<Vec<_>>()
        .join("\n")
}

fn code(text: String) -> Block {
    Block::Code(Code {
        text,
        language: Some("wit".to_owned()),
    })
}

impl Reading {
    fn prose(&mut self) {
        if self.docs.is_empty() {
            return;
        }
        let value = std::mem::take(&mut self.docs).join("\n");
        self.blocks.push(Block::Markdown { value });
    }

    fn used(&mut self) {
        if !self.uses.is_empty() {
            let uses = std::mem::take(&mut self.uses);
            self.blocks.push(code(dedented(&uses)));
        }
    }

    fn titled(&mut self, title: String) {
        self.used();
        self.blocks.push(Block::Heading { value: title });
        self.prose();
    }

    fn finished(&mut self) {
        let item = std::mem::take(&mut self.item);
        let first = item.first().map_or("", |line| line.trim());
        if first.starts_with("use ") && self.docs.is_empty() {
            self.uses.extend(item);
            return;
        }
        self.used();
        self.prose();
        self.blocks.push(code(dedented(&item)));
    }

    fn line(&mut self, line: &str) {
        let trimmed = line.trim();
        if !self.item.is_empty() {
            self.item.push(line.to_owned());
            if !trimmed.starts_with("//") {
                self.open += opened(trimmed);
            }
            if self.open <= 0 && (trimmed.ends_with(';') || trimmed.ends_with('}')) {
                self.open = 0;
                self.finished();
            }
            return;
        }
        if let Some(doc) = trimmed.strip_prefix("///") {
            self.docs
                .push(doc.strip_prefix(' ').unwrap_or(doc).to_owned());
            return;
        }
        if trimmed.is_empty() || trimmed.starts_with("//") {
            return;
        }
        if let Some(package) = trimmed.strip_prefix("package ") {
            self.titled(package.trim_end_matches(';').trim().to_owned());
            return;
        }
        if trimmed == "}" && self.inside {
            self.used();
            self.docs.clear();
            self.inside = false;
            return;
        }
        let head = trimmed.trim_end_matches('{').trim();
        if !self.inside
            && (head.starts_with("interface ") || head.starts_with("world "))
            && trimmed.ends_with('{')
        {
            self.titled(head.to_owned());
            self.inside = true;
            return;
        }
        self.item.push(line.to_owned());
        self.open = opened(trimmed);
        if self.open <= 0 && (trimmed.ends_with(';') || trimmed.ends_with('}')) {
            self.open = 0;
            self.finished();
        }
    }
}

pub fn documented(text: &str) -> Vec<Block> {
    let mut reading = Reading::default();
    for line in text.lines() {
        reading.line(line);
    }
    if !reading.item.is_empty() {
        reading.finished();
    }
    reading.used();
    reading.prose();
    if reading.blocks.is_empty() {
        reading.blocks.push(Block::Text {
            value: "There's no WIT here yet.".to_owned(),
        });
    }
    reading.blocks
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(blocks: &[Block]) -> Vec<String> {
        blocks
            .iter()
            .map(|block| match block {
                Block::Heading { value } => format!("# {value}"),
                Block::Markdown { value } | Block::Text { value } => value.clone(),
                Block::Code(code) => format!("```\n{}", code.text),
                _ => "?".to_owned(),
            })
            .collect()
    }

    const WIT: &str = r"/// Follows each terminal's repo.
package mozaic:git@0.1.0;

interface types {
  use mozaic:ui/section@0.1.0.{block};
  use mozaic:common/types@0.1.0.{content-ref};

  /// A terminal's repo.
  /// Seen when its folder changes.
  record repo-seen {
    /// Where it is, such as `{root}/app`.
    root: string,

    branch: option<string>,
  }

  enum state { clean, dirty }
}

interface requests {
  // Not documented here.
  status: func(path: string) -> result<string, string>;
  /// Switches the repo's branch.
  switch: func(
    branch: string,
  ) -> result<_, string>;
}
";

    #[test]
    fn wit_reads_as_headings_with_each_items_docs_above_its_definition() {
        assert_eq!(
            shown(&documented(WIT)),
            [
                "# mozaic:git@0.1.0",
                "Follows each terminal's repo.",
                "# interface types",
                "```\nuse mozaic:ui/section@0.1.0.{block};\nuse mozaic:common/types@0.1.0.{content-ref};",
                "A terminal's repo.\nSeen when its folder changes.",
                "```\nrecord repo-seen {\n  /// Where it is, such as `{root}/app`.\n  root: string,\n\n  branch: option<string>,\n}",
                "```\nenum state { clean, dirty }",
                "# interface requests",
                "```\nstatus: func(path: string) -> result<string, string>;",
                "Switches the repo's branch.",
                "```\nswitch: func(\n  branch: string,\n) -> result<_, string>;",
            ]
        );
    }

    #[test]
    fn text_without_wit_says_so_and_an_unfinished_item_still_shows() {
        assert_eq!(shown(&documented("")), ["There's no WIT here yet."]);
        assert_eq!(
            shown(&documented("interface x {\n  record half {\n    a: u8,")),
            ["# interface x", "```\nrecord half {\n  a: u8,"]
        );
    }
}
