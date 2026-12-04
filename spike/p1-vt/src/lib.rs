pub mod blocks;
pub mod frame;
pub mod keys;
pub mod mouse;
pub mod osc;
pub mod runs;
pub mod session;

use portable_pty::CommandBuilder;

pub fn zsh_with_integration() -> CommandBuilder {
    let mut command = CommandBuilder::new("/bin/zsh");
    command.args(["-d", "-i"]);
    command.env("ZDOTDIR", concat!(env!("CARGO_MANIFEST_DIR"), "/shell/zsh"));
    command.env("TERM", "xterm-256color");
    command.cwd(std::env::var("HOME").unwrap_or_else(|_| "/".into()));
    command
}
