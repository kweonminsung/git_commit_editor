mod app;
mod components;
mod forms;
mod types;

use std::io;

use gitedit::{CommitDetail, Repository};
use ratatui::crossterm::{
    event::{self, DisableBracketedPaste, EnableBracketedPaste, Event, KeyEventKind},
    execute, terminal,
};

use crate::error::Error;
use app::{Action, App};
use types::{CommitItem, Mode};

pub(super) fn run(repository: &Repository) -> Result<(), Error> {
    let mut app = App::default();
    app.set_commits(load_commits(repository)?);
    let mut terminal = ratatui::try_init().map_err(|source| {
        // Initialization may fail after enabling raw mode.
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
    loop {
        let mut usable = false;
        terminal
            .draw(|frame| {
                let render_state = components::render(frame, &app);
                usable = render_state.usable;
                if let Some(list_scroll) = render_state.list_scroll {
                    app.list_top = list_scroll.top;
                    app.list_column = list_scroll.column;
                }
                if usable {
                    app.dialog_scroll = app.dialog_scroll.min(render_state.dialog_max_scroll);
                }
            })
            .map_err(Error::UiDraw)?;
        let action = match event::read().map_err(Error::UiInput)? {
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
                match repository.prepare_rewrite(edits) {
                    Ok(plan) => app.confirm_rewrite(plan, edit_count),
                    Err(error) => app.show_alert(error.to_string()),
                }
            }
            Some(Action::Apply(plan)) => match plan.apply() {
                Ok(()) => app.finish_rewrite(load_commits(repository)),
                Err(error) => app.show_alert(format!("Failed to apply changes: {error}")),
            },
            None => {}
        }
    }
    Ok(())
}

fn load_commits(repository: &Repository) -> Result<Vec<CommitDetail>, Error> {
    let mut commits = repository.commits()?;
    for commit in &mut commits {
        if let Some(message) = &mut commit.message {
            message.truncate(message.trim_end_matches('\n').len());
            let leading_newlines = message.len() - message.trim_start_matches('\n').len();
            message.replace_range(..leading_newlines, "");
        }
    }
    Ok(commits)
}

struct RestoreTerminal;

impl Drop for RestoreTerminal {
    fn drop(&mut self) {
        let _ = execute!(io::stdout(), DisableBracketedPaste);
        ratatui::restore();
    }
}
