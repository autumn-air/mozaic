use std::process::ExitCode;

const ALREADY_RUNNING: u8 = 75;

#[tokio::main]
async fn main() -> anyhow::Result<ExitCode> {
    match mozaicd::serve(mozaicd::Paths::from_env()?).await {
        Err(error) if error.is::<mozaicd::AlreadyRunning>() => {
            eprintln!("mozaicd: {error}");
            Ok(ExitCode::from(ALREADY_RUNNING))
        }
        served => served.map(|()| ExitCode::SUCCESS),
    }
}
