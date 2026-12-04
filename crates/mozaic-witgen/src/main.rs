use std::path::Path;

use anyhow::bail;

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let [_, wit, rs_flag, rs_dir, ts_flag, ts_dir] = args.as_slice() else {
        bail!("usage: mozaic-witgen <file.wit> --rs <dir> --ts <dir>");
    };
    if rs_flag != "--rs" || ts_flag != "--ts" {
        bail!("usage: mozaic-witgen <file.wit> --rs <dir> --ts <dir>");
    }
    let file = mozaic_witgen::generate(Path::new(wit))?;
    std::fs::write(
        Path::new(rs_dir).join(format!("{}.rs", file.stem)),
        &file.rust,
    )?;
    std::fs::write(
        Path::new(ts_dir).join(format!("{}.ts", file.stem)),
        &file.typescript,
    )?;
    std::fs::write(
        Path::new(rs_dir).join(format!("{}_strategies.rs", file.stem)),
        &file.strategies,
    )?;
    println!("generated {0}.rs, {0}_strategies.rs, and {0}.ts", file.stem);
    Ok(())
}
