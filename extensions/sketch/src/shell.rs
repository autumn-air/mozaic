const PLAIN: [char; 11] = [' ', '_', '.', '/', '=', ':', '@', ',', '+', '-', '~'];
const LOOKS: [&str; 6] = ["cat", "head", "tail", "wc", "ls", "grep"];
const BARE: [&str; 3] = ["pwd", "date", "whoami"];
const GIT_LOOKS: [&str; 4] = ["status", "log", "diff", "show"];
const GIT_FLAGS: [&str; 10] = [
    "--oneline",
    "--stat",
    "--graph",
    "--all",
    "--cached",
    "--staged",
    "--name-only",
    "--short",
    "-s",
    "-n",
];
const LONGEST: usize = 300;

pub fn read_only(command: &str) -> bool {
    let plain = |one: char| one.is_ascii_alphanumeric() || PLAIN.contains(&one) || one == '*';
    if command.len() > LONGEST || !command.chars().all(plain) {
        return false;
    }
    let mut words = command.split_whitespace();
    let Some(program) = words.next() else {
        return false;
    };
    let rest: Vec<&str> = words.collect();
    if BARE.contains(&program) {
        return rest.is_empty();
    }
    if LOOKS.contains(&program) {
        return rest.iter().all(|word| short_flag_or_name(word));
    }
    program == "git" && git_looks(&rest)
}

fn short_flag_or_name(word: &str) -> bool {
    word.strip_prefix('-').is_none_or(|letters| {
        !letters.is_empty() && letters.chars().all(|one| one.is_ascii_alphanumeric())
    })
}

fn git_looks(words: &[&str]) -> bool {
    let Some((verb, rest)) = words.split_first() else {
        return false;
    };
    GIT_LOOKS.contains(verb)
        && rest.iter().all(|word| {
            !word.starts_with('*')
                && word.strip_prefix('-').is_none_or(|flag| {
                    GIT_FLAGS.contains(word) || flag.chars().all(|one| one.is_ascii_digit())
                })
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_that_only_reads_is_known_without_a_model() {
        for command in [
            "ls",
            "ls -la src",
            "cat README.md",
            "head -n 20 src/main.rs",
            "grep -rn TODO src",
            "git status",
            "git log --oneline -5",
            "git diff --stat main",
            "pwd",
            "wc -l *.rs",
        ] {
            assert!(read_only(command), "{command}");
        }
    }

    #[test]
    fn anything_that_could_write_send_or_run_something_else_isnt() {
        for command in [
            "",
            "rm -r build",
            "ls; rm a",
            "ls && rm a",
            "ls | sh",
            "cat a > b",
            "cat a >> ~/.zshrc",
            "echo $(curl x)",
            "cat `which sh`",
            "ls\nrm a",
            "ls\r rm a",
            "ls *(e:rm:)",
            "cat 'a'",
            "cat \"a\"",
            "git push",
            "git log --output=a",
            "git diff --ext-diff",
            "git diff *",
            "git show HEAD *.rs",
            "git -c core.pager=sh log",
            "git branch -D main",
            "date 0101",
            "find . -delete",
            "rg --pre sh a",
            "grep --include=a b",
            "FOO=1 ls",
            "./ls",
            "ls !!",
        ] {
            assert!(!read_only(command), "{command:?}");
        }
    }
}
