include!(concat!(env!("OUT_DIR"), "/package.rs"));

#[cfg(feature = "strategies")]
pub mod strategies {
    include!(concat!(env!("OUT_DIR"), "/package_strategies.rs"));
}
