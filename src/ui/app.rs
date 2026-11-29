use std::ops::ControlFlow;

use crossterm::event::{Event, EventStream, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use futures::StreamExt;
use git2::Repository;
use ratatui::DefaultTerminal;

use super::{
    CommitItem, Mode, components,
    forms::{DateForm, MessageForm, SingleCommitForm},
    types::PaneFocus,
};
use crate::error::Error;
use crate::git::{self, CommitDetail, CommitEdit, RewritePlan};

#[cfg(test)]
mod tests;

#[derive(Debug)]
pub(super) enum Dialog {
    EditMode(usize),
    Alert(String),
    Confirm { plan: RewritePlan, message: String },
    Help,
}

enum Action {
    Prepare(Vec<CommitEdit>),
    Apply(RewritePlan),
    Quit,
}

#[derive(Debug, Default)]
pub(super) struct App {
    pub(super) mode: Mode,
    pub(super) dialog: Option<Dialog>,
    pub(super) list_row: usize,
    pub(super) list_column: usize,
    pub(super) commit_items: Vec<CommitItem>,
    // Keep the last search and replacement when returning to the commit list.
    pub(super) message_form: MessageForm,
}

impl App {
    fn load_commits(&mut self, repository: &Repository) -> Result<(), Error> {
        self.commit_items = git::get_commits(repository)?
            .into_iter()
            .map(|commit| CommitItem {
                selected: false,
                commit,
            })
            .collect();
        self.list_row = self.commit_items.len().saturating_sub(1);
        self.list_column = 0;
        Ok(())
    }

    pub(super) async fn run(
        mut self,
        mut terminal: DefaultTerminal,
        repository: &Repository,
    ) -> Result<(), Error> {
        self.load_commits(repository)?;
        let mut events = EventStream::new();

        loop {
            terminal
                .draw(|frame| components::draw(&mut self, frame))
                .map_err(Error::UiDraw)?;
            if let Some(Ok(Event::Key(key))) = events.next().await
                && key.kind == KeyEventKind::Press
                && let Some(action) = self.handle_key(key)
                && self.handle_action(repository, action).is_break()
            {
                break;
            }
        }
        Ok(())
    }

    fn handle_key(&mut self, key: KeyEvent) -> Option<Action> {
        if let Some(dialog) = self.dialog.take() {
            return self.handle_dialog_key(dialog, key);
        }

        if is_cancel_key(key) {
            if matches!(self.mode, Mode::ViewCommits) {
                return Some(Action::Quit);
            }
            self.return_to_commit_list();
            return None;
        }

        match (key.modifiers, key.code) {
            (KeyModifiers::CONTROL, KeyCode::Char('h' | 'H')) => {
                self.dialog = Some(Dialog::Help);
            }
            (KeyModifiers::CONTROL, KeyCode::Char('a' | 'A')) => {
                if matches!(self.mode, Mode::ViewCommits) {
                    let select = self.count_selected_commits() != self.commit_items.len();
                    for item in &mut self.commit_items {
                        item.selected = select;
                    }
                }
            }
            (_, KeyCode::Tab | KeyCode::BackTab) => {
                if let Mode::EditMultipleMessage { focus } | Mode::EditMultipleDate { focus, .. } =
                    &mut self.mode
                {
                    *focus = match *focus {
                        PaneFocus::List => PaneFocus::Form,
                        PaneFocus::Form => PaneFocus::List,
                    };
                }
            }
            (_, KeyCode::Enter) if matches!(self.mode, Mode::ViewCommits) => {
                let count = self.count_selected_commits();
                self.dialog = Some(if count == 0 {
                    Dialog::Alert("Please select at least one commit to edit.".into())
                } else {
                    Dialog::EditMode(usize::from(count != 1))
                });
            }
            (_, KeyCode::Enter) => match self.prepare_action() {
                Ok(action) => return Some(action),
                Err(error) => self.dialog = Some(Dialog::Alert(error.to_string())),
            },
            (_, code) => self.handle_mode_key(code),
        }
        None
    }

    fn handle_dialog_key(&mut self, dialog: Dialog, key: KeyEvent) -> Option<Action> {
        if is_cancel_key(key) {
            return None;
        }

        match (dialog, key.code) {
            (Dialog::Alert(_) | Dialog::Help, _) => {}
            (Dialog::Confirm { plan, .. }, KeyCode::Enter | KeyCode::Char(' ')) => {
                return Some(Action::Apply(plan));
            }
            (Dialog::EditMode(cursor), KeyCode::Up | KeyCode::Down) => {
                let first = usize::from(self.count_selected_commits() != 1);
                let next = if key.code == KeyCode::Up {
                    if cursor == first { 2 } else { cursor - 1 }
                } else if cursor == 2 {
                    first
                } else {
                    cursor + 1
                };
                self.dialog = Some(Dialog::EditMode(next));
            }
            (Dialog::EditMode(cursor), KeyCode::Enter | KeyCode::Char(' ')) => match cursor {
                0 => {
                    let selected = self.selected_commits().next().cloned();
                    if let Some(commit) = selected {
                        self.mode = Mode::EditSingleCommit(SingleCommitForm::new(commit));
                    }
                }
                1 => {
                    self.mode = Mode::EditMultipleMessage {
                        focus: PaneFocus::Form,
                    };
                }
                2 => {
                    self.mode = Mode::EditMultipleDate {
                        form: DateForm::default(),
                        focus: PaneFocus::Form,
                    };
                }
                _ => {}
            },
            (dialog, _) => self.dialog = Some(dialog),
        }
        None
    }

    fn handle_mode_key(&mut self, key: KeyCode) {
        match &mut self.mode {
            Mode::ViewCommits if key == KeyCode::Char(' ') => {
                if let Some(item) = self.commit_items.get_mut(self.list_row) {
                    item.selected = !item.selected;
                }
            }
            Mode::EditSingleCommit(form) => form.handle_key(key),
            Mode::EditMultipleMessage {
                focus: PaneFocus::Form,
            } => {
                self.message_form.handle_key(key);
            }
            Mode::EditMultipleDate {
                form,
                focus: PaneFocus::Form,
            } => {
                form.handle_key(key);
            }
            _ => self.navigate_list(key),
        }
    }

    fn navigate_list(&mut self, key: KeyCode) {
        let last = self.commit_items.len().saturating_sub(1);
        let row = &mut self.list_row;
        let column = &mut self.list_column;
        match key {
            KeyCode::Up => *row = row.saturating_sub(1),
            KeyCode::Down => *row = (*row + 1).min(last),
            KeyCode::Left => *column = column.saturating_sub(1),
            KeyCode::Right => *column += 1,
            KeyCode::Home | KeyCode::End if !matches!(self.mode, Mode::EditMultipleDate { .. }) => {
                *row = if key == KeyCode::Home { 0 } else { last };
            }
            _ => {}
        }
    }

    pub(super) fn count_selected_commits(&self) -> usize {
        self.selected_commits().count()
    }

    fn selected_commits(&self) -> impl Iterator<Item = &CommitDetail> {
        self.commit_items
            .iter()
            .filter(|item| item.selected)
            .map(|item| &item.commit)
    }

    fn return_to_commit_list(&mut self) {
        self.mode = Mode::ViewCommits;
        self.message_form.focus = Default::default();
    }

    fn prepare_action(&self) -> Result<Action, Error> {
        let edits = match &self.mode {
            Mode::EditSingleCommit(form) => form.prepare_edit()?.into_iter().collect(),
            Mode::EditMultipleMessage { .. } => self.message_edits()?,
            Mode::EditMultipleDate { form, .. } => self.date_edits(form)?,
            Mode::ViewCommits => unreachable!("saving is only available in edit modes"),
        };
        if edits.is_empty() {
            return Err(Error::Git("No changes to apply.".into()));
        }
        Ok(Action::Prepare(edits))
    }

    fn message_edits(&self) -> Result<Vec<CommitEdit>, Error> {
        let Some(regex) = self.message_form.compile_regex()? else {
            return Ok(Vec::new());
        };
        Ok(self
            .selected_commits()
            .filter_map(|commit| {
                let message = self.message_form.replace(&regex, &commit.message);
                (message != commit.message).then(|| CommitEdit {
                    id: commit.id,
                    message: Some(message.into_owned()),
                    dates: None,
                })
            })
            .collect())
    }

    fn date_edits(&self, form: &DateForm) -> Result<Vec<CommitEdit>, Error> {
        let mut edits = Vec::new();
        for commit in self.selected_commits() {
            let dates = form.adjusted_dates(commit)?;
            if dates.committer != commit.date || dates.author.timestamp() != commit.author_timestamp
            {
                edits.push(CommitEdit {
                    id: commit.id,
                    message: None,
                    dates: Some(dates),
                });
            }
        }
        Ok(edits)
    }

    fn handle_action(&mut self, repository: &Repository, action: Action) -> ControlFlow<()> {
        match action {
            Action::Quit => return ControlFlow::Break(()),
            Action::Prepare(edits) => {
                let message = match &self.mode {
                    Mode::EditSingleCommit(form) => {
                        let id = form.commit.id.to_string();
                        format!("Apply changes to commit {}?", &id[..8])
                    }
                    Mode::EditMultipleDate { .. } => {
                        format!("Apply date adjustment to {} commit(s)?", edits.len())
                    }
                    _ => format!("Apply changes to {} commit(s)?", edits.len()),
                };
                self.dialog = Some(match RewritePlan::prepare(repository, edits) {
                    Ok(plan) if plan.is_empty() => Dialog::Alert("No changes to apply.".into()),
                    Ok(plan) => Dialog::Confirm { plan, message },
                    Err(error) => Dialog::Alert(error.to_string()),
                });
            }
            Action::Apply(plan) => {
                if let Err(error) = plan.apply(repository) {
                    self.dialog = Some(Dialog::Alert(format!("Failed to apply changes: {error}")));
                    return ControlFlow::Continue(());
                }
                self.return_to_commit_list();
                if let Err(error) = self.load_commits(repository) {
                    self.dialog = Some(Dialog::Alert(format!(
                        "Changes saved. Failed to reload commits: {error}"
                    )));
                }
            }
        }
        ControlFlow::Continue(())
    }
}

fn is_cancel_key(key: KeyEvent) -> bool {
    matches!(
        (key.modifiers, key.code),
        (_, KeyCode::Esc) | (KeyModifiers::CONTROL, KeyCode::Char('c' | 'C'))
    )
}
