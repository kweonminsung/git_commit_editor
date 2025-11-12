mod cli;
mod ui;
mod git;
mod error;

// use crate::ui::App;

#[tokio::main]
async fn main() {
    cli::execute().await;

    // let terminal = ratatui::init();
    // let result = App::new().run(terminal).await;
    // ratatui::restore();
    // result

}
