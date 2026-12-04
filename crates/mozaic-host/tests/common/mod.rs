use std::path::Path;

pub fn built(path: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .join(path);
    std::fs::read(&path).unwrap_or_else(|_| {
        panic!(
            "{} is missing. Run scripts/build-wasm first",
            path.display()
        )
    })
}
