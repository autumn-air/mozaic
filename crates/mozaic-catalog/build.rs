fn main() -> anyhow::Result<()> {
    mozaic_witgen::repo_build_script("../..", "../../extensions/catalog/wit/catalog.wit")
}
