use std::process;

use futures::executor;

mod cli;
mod error;
mod git;
mod ui;

fn main() {
    if let Err(error) = cli::execute().and_then(|repository| {
        executor::block_on(ui::run(&repository))
            .map_err(|source| error::Error::UiRun(Box::new(source)))
    }) {
        eprintln!("Error: {error}");
        process::exit(1);
    }
}
