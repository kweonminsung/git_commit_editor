use std::process;

mod cli;
mod error;
mod git;
mod ui;

fn main() {
    if let Err(error) = cli::execute().and_then(|repository| {
        ui::run(&repository).map_err(|source| error::Error::UiRun(Box::new(source)))
    }) {
        eprintln!("Error: {error}");
        process::exit(1);
    }
}
