mod app;
mod components;
mod forms;
mod types;

use std::io;

use crossterm::{
    event::{DisableBracketedPaste, EnableBracketedPaste, Event, EventStream, KeyEventKind},
    execute,
};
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
    match execute!(io::stdout(), EnableBracketedPaste) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::Unsupported => {}
        Err(error) => return Err(Error::UiInit(error)),
    }
    let mut events = EventStream::new();

    loop {
        let mut usable = false;
        terminal
            .draw(|frame| {
                let layout = components::draw(&app, frame);
                usable = layout.usable;
                if let Some(list) = layout.list {
                    app.list_top = list.top;
                    app.list_column = list.column;
                }
                if usable {
                    app.dialog_scroll = app.dialog_scroll.min(layout.dialog_max_scroll);
                }
            })
            .map_err(Error::UiDraw)?;
        let Some(event) = events.next().await else {
            break;
        };
        let action = match event.map_err(Error::UiInput)? {
            Event::Key(key) if key.kind == KeyEventKind::Press && usable => app.handle_key(key),
            Event::Key(key) if key.kind == KeyEventKind::Press && app::is_cancel_key(key) => break,
            Event::Paste(text) if usable => {
                app.handle_paste(&text);
                None
            }
            _ => continue,
        };
        match action {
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
        let _ = execute!(io::stdout(), DisableBracketedPaste);
        ratatui::restore();
    }
}
