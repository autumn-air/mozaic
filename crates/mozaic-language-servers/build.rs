fn main() -> anyhow::Result<()> {
    mozaic_witgen::repo_build_script(
        "../..",
        "../../extensions/language-servers/wit/language-servers.wit",
    )
}
