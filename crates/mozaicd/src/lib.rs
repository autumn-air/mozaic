mod activity;
mod cargo_workspace;
mod core;
mod environment;
mod extensions;
mod input;
pub mod installed;
mod kit;
mod naming;
mod paths;
mod ports;
mod remembered;
mod server;
mod settings;
mod shells;
mod terminal;
mod terminals;
mod tools;
mod trash;
mod watches;

pub use cargo_workspace::{write_extensions_workspace, write_workspace_in};
pub use core::{Core, Wiring};
pub use extensions::{BUILDING, check_folder, unoffered};
pub use installed::downloaded;
pub use paths::Paths;
pub use server::{AlreadyRunning, serve};
pub use settings::{Kept, Limits, Settings};
pub use tools::{ADDED, READS_CONFIRMED, added, json_schema, short_name};
pub use trash::trashed;

pub const RELEASE: Option<&str> = option_env!("MOZAIC_VERSION");
pub const VERSION: &str = version_said(RELEASE);

const fn version_said(release: Option<&'static str>) -> &'static str {
    match release {
        Some(version) => version,
        None => env!("CARGO_PKG_VERSION"),
    }
}

#[cfg(test)]
mod tests {
    use super::version_said;

    #[test]
    fn a_packaged_build_says_its_release_and_a_checkout_says_the_crates_version() {
        assert_eq!(version_said(Some("0.2.0-rc.1+abc")), "0.2.0-rc.1+abc");
        assert_eq!(version_said(None), env!("CARGO_PKG_VERSION"));
    }
}
