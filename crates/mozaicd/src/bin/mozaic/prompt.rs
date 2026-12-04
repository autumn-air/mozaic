use std::io::{BufRead, IsTerminal, Write};

pub fn answerable() -> bool {
    std::io::stdin().is_terminal()
}

pub fn confirmed(question: &str, yes_by_default: bool) -> bool {
    let choices = if yes_by_default { "[Y/n]" } else { "[y/N]" };
    print!("{question} {choices} ");
    drop(std::io::stdout().flush());
    let mut answer = String::new();
    if std::io::stdin().lock().read_line(&mut answer).is_err() {
        return false;
    }
    match answer.trim().to_ascii_lowercase().as_str() {
        "" => yes_by_default,
        "y" | "yes" => true,
        _ => false,
    }
}
