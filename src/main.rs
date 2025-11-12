mod cli;
mod error;
mod git;
mod ui;

#[tokio::main]
async fn main() {
    if let Err(e) = async {
        cli::execute().await?;
        ui::initialize().await?;

        Ok::<(), error::Error>(())
    }
    .await
    {
        eprintln!("Error: {}", e);
        std::process::exit(1);
    }
}
