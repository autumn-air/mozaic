fn main() -> anyhow::Result<()> {
    mozaic_witgen::repo_build_script("../..", "../../extensions/containers/wit/containers.wit")
}
