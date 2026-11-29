mod app;
mod components;
mod forms;
mod types;

use crossterm::event::{Event, EventStream, KeyEventKind};
use futures::StreamExt;
use git2::Repository;
use ratatui::crossterm::terminal;

use crate::{error::Error, git};
use app::{Action, App};
use types::{CommitItem, Mode};

pub async fn run(repository: &Repository) -> Result<(), Error> {
    let mut app = App::default();
    app.set_commits(git::get_commits(repository)?);
    let mut terminal = ratatui::try_init().map_err(|source| {
        // Use Ratatui's Crossterm state to detect a partially opened terminal.
        if matches!(terminal::is_raw_mode_enabled(), Ok(true)) {
            ratatui::restore();
        }
        Error::UiInit(source)
    })?;
    let _restore = RestoreTerminal;
    let mut events = EventStream::new();

    loop {
        terminal
            .draw(|frame| {
                if let Some(column) = components::draw(&app, frame) {
                    app.list_column = column;
                }
            })
            .map_err(Error::UiDraw)?;
        let Some(event) = events.next().await else {
            break;
        };
        let Event::Key(key) = event.map_err(Error::UiInput)? else {
            continue;
        };
        if key.kind != KeyEventKind::Press {
            continue;
        }
        match app.handle_key(key) {
            Some(Action::Quit) => break,
            Some(Action::Prepare(edits)) => {
                let edit_count = edits.len();
                match git::RewritePlan::prepare(repository, edits) {
                    Ok(plan) => app.confirm_rewrite(plan, edit_count),
                    Err(error) => app.show_alert(error.to_string()),
                }
            }
            Some(Action::Apply(plan)) => match plan.apply(repository) {
                Ok(()) => app.finish_rewrite(git::get_commits(repository)),
                Err(error) => app.show_alert(format!("Failed to apply changes: {error}")),
            },
            None => {}
        }
    }
    Ok(())
}

struct RestoreTerminal;

impl Drop for RestoreTerminal {
    fn drop(&mut self) {
        ratatui::restore();
    }
}
