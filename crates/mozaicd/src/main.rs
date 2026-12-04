#[tokio::main]
async fn main() -> anyhow::Result<()> {
    mozaicd::serve(mozaicd::Paths::from_env()?).await
}
