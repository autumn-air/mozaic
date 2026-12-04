#![cfg_attr(
    target_pointer_width = "64",
    expect(
        clippy::large_enum_variant,
        reason = "generated from ui.wit, where a stream entry is far larger than a divider"
    )
)]

include!(concat!(env!("OUT_DIR"), "/package.rs"));

#[cfg(feature = "strategies")]
pub mod strategies {
    include!(concat!(env!("OUT_DIR"), "/package_strategies.rs"));
}
