#[allow(dead_code)]
mod events {
    include!("../tests/generated/mozaic_terminal.rs");
}

use anyhow::{Context, bail};
use mozaic_witgen::Validator;
use wit_parser::{Resolve, Type};

fn fixture_validator() -> anyhow::Result<Validator> {
    let mut resolve = Resolve::default();
    resolve.push_file(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/terminal.wit"
    ))?;
    let ty = resolve
        .types
        .iter()
        .find_map(|(id, def)| (def.name.as_deref() == Some("fixture")).then_some(Type::Id(id)))
        .context("terminal.wit has no `fixture` type")?;
    Validator::new(&resolve, ty)
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let [_, input, output] = args.as_slice() else {
        bail!("usage: wit_json_reencode <in.json> <out.json>");
    };
    let text = std::fs::read_to_string(input).with_context(|| format!("reading {input}"))?;
    fixture_validator()?
        .validate(&serde_json::from_str(&text)?)
        .with_context(|| format!("Rust's validator rejected {input}"))?;
    let decoded: events::Fixture =
        serde_json::from_str(&text).with_context(|| format!("Rust could not decode {input}"))?;
    std::fs::write(output, serde_json::to_string(&decoded)?)?;
    println!(
        "rust: validated, decoded and re-encoded {} events and {} replies",
        decoded.events.len(),
        decoded.replies.len()
    );
    Ok(())
}
