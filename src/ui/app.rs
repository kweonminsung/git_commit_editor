use gitedit::{CommitDetail, CommitEdit, RewritePlan};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::{
    CommitItem, Mode,
    forms::{DateForm, EditError, MessageForm, SingleCommitForm, SingleField},
    types::{Direction, PaneFocus},
};
use crate::error::Error;

#[cfg(test)]
mod tests;

#[derive(Debug)]
pub(super) enum Dialog<'repository> {
    EditMode(EditMenu),
    Alert(String),
    Confirm {
        plan: RewritePlan<'repository>,
        message: String,
    },
    Help,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum EditChoice {
    Single,
    Message,
    Date,
}

impl EditChoice {
    pub(super) const ALL: [Self; 3] = [Self::Single, Self::Message, Self::Date];
}

#[derive(Debug)]
pub(super) struct EditMenu {
    choices: &'static [EditChoice],
    selected_index: usize,
}

impl EditMenu {
    fn new(selected_count: usize) -> Option<Self> {
        let choices = match selected_count {
            0 => return None,
            1 => &EditChoice::ALL[..],
            _ => &EditChoice::ALL[1..],
        };
        Some(Self {
            choices,
            selected_index: 0,
        })
    }

    pub(super) fn selected(&self) -> EditChoice {
        self.choices[self.selected_index]
    }

    pub(super) fn choices(&self) -> &[EditChoice] {
        self.choices
    }

    fn move_selection(&mut self, direction: Direction) {
        self.selected_index = direction.cycle(self.selected_index, self.choices.len());
    }
}

pub(super) enum Action<'repository> {
    Prepare(Vec<CommitEdit>),
    Apply(RewritePlan<'repository>),
    Quit,
}

#[derive(Debug, Default)]
pub(super) struct App<'repository> {
    pub(super) mode: Mode,
    pub(super) dialog: Option<Dialog<'repository>>,
    pub(super) dialog_scroll: usize,
    pub(super) status: Option<String>,
    pub(super) list_row: usize,
    pub(super) list_top: usize,
    pub(super) list_column: usize,
    pub(super) commit_items: Vec<CommitItem>,
    // Keep the last search and replacement when returning to the commit list.
    pub(super) message_form: MessageForm,
}

impl<'repository> App<'repository> {
    pub(super) fn set_commits(&mut self, commits: Vec<CommitDetail>) {
        self.commit_items = commits
            .into_iter()
            .map(|commit| CommitItem {
                selected: false,
                commit,
            })
            .collect();
        self.list_row = self.commit_items.len().saturating_sub(1);
        self.list_top = 0;
        self.list_column = 0;
    }

    pub(super) fn handle_key(&mut self, key: KeyEvent) -> Option<Action<'repository>> {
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

        self.status = None;
        self.dialog_scroll = 0;
        match (key.modifiers, key.code) {
            (_, KeyCode::F(1)) | (KeyModifiers::CONTROL, KeyCode::Char('h' | 'H')) => {
                self.dialog = Some(Dialog::Help);
            }
            (KeyModifiers::CONTROL, KeyCode::Char('a' | 'A'))
                if matches!(self.mode, Mode::ViewCommits) =>
            {
                let selected = self.commit_items.iter().any(|item| !item.selected);
                for item in &mut self.commit_items {
                    item.selected = selected;
                }
            }
            (_, KeyCode::Tab | KeyCode::BackTab) => match &mut self.mode {
                Mode::EditSingleCommit(form) => form.handle_key(key.code),
                Mode::EditMultipleMessage { focus } | Mode::EditMultipleDate { focus, .. } => {
                    *focus = match focus {
                        PaneFocus::List => PaneFocus::Form,
                        PaneFocus::Form => PaneFocus::List,
                    };
                }
                Mode::ViewCommits => {}
            },
            (KeyModifiers::ALT, KeyCode::Enter)
            | (KeyModifiers::CONTROL, KeyCode::Char('j' | 'J')) => {
                if let Mode::EditSingleCommit(form) = &mut self.mode
                    && form.focus == SingleField::Message
                {
                    form.paste("\n");
                }
            }
            (_, KeyCode::Enter) if matches!(self.mode, Mode::ViewCommits) => {
                if !self.commit_items.is_empty() {
                    self.dialog = Some(match EditMenu::new(self.count_selected_commits()) {
                        Some(menu) => Dialog::EditMode(menu),
                        None => Dialog::Alert(
                            "Select commits with Space or Ctrl+A before editing.".into(),
                        ),
                    });
                }
            }
            (_, KeyCode::Enter) => match self.prepare_edits() {
                Ok(edits) if edits.is_empty() => self.show_alert("No changes to apply.".into()),
                Ok(edits) => return Some(Action::Prepare(edits)),
                Err(error) => self.show_alert(error.to_string()),
            },
            (modifiers, KeyCode::Char(_))
                if modifiers.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) => {}
            (_, key_code) => self.handle_mode_key(key_code),
        }
        None
    }

    fn handle_dialog_key(
        &mut self,
        dialog: Dialog<'repository>,
        key: KeyEvent,
    ) -> Option<Action<'repository>> {
        if is_cancel_key(key) {
            return None;
        }

        match (dialog, key.code) {
            (
                dialog @ (Dialog::Alert(_) | Dialog::Help | Dialog::Confirm { .. }),
                KeyCode::Up | KeyCode::Down,
            ) => {
                self.dialog_scroll = if key.code == KeyCode::Up {
                    self.dialog_scroll.saturating_sub(1)
                } else {
                    self.dialog_scroll.saturating_add(1)
                };
                self.dialog = Some(dialog);
            }
            (Dialog::Alert(_) | Dialog::Help, _) => {}
            (Dialog::Confirm { plan, .. }, KeyCode::Char('s' | 'S'))
                if key.modifiers == KeyModifiers::CONTROL =>
            {
                return Some(Action::Apply(plan));
            }
            (Dialog::EditMode(mut menu), KeyCode::Up | KeyCode::Down) => {
                let direction = if key.code == KeyCode::Up {
                    Direction::Previous
                } else {
                    Direction::Next
                };
                menu.move_selection(direction);
                self.dialog = Some(Dialog::EditMode(menu));
            }
            (Dialog::EditMode(menu), KeyCode::Enter | KeyCode::Char(' ')) => {
                match menu.selected() {
                    EditChoice::Single => {
                        let commit = self.selected_commits().next().cloned()?;
                        self.mode = Mode::EditSingleCommit(SingleCommitForm::new(commit));
                    }
                    EditChoice::Message => {
                        self.mode = Mode::EditMultipleMessage {
                            focus: PaneFocus::Form,
                        };
                    }
                    EditChoice::Date => {
                        self.mode = Mode::EditMultipleDate {
                            form: DateForm::default(),
                            focus: PaneFocus::Form,
                        };
                    }
                }
            }
            (dialog, _) => self.dialog = Some(dialog),
        }
        None
    }

    pub(super) fn handle_paste(&mut self, text: &str) {
        if self.dialog.is_some() {
            return;
        }
        let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
        let text: String = normalized
            .chars()
            .filter(|character| !character.is_control() || matches!(character, '\n' | '\t'))
            .collect();
        match &mut self.mode {
            Mode::EditSingleCommit(form) => form.paste(&text),
            Mode::EditMultipleMessage {
                focus: PaneFocus::Form,
            } => self.message_form.paste(&text),
            _ => {}
        }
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
        let last_row = self.commit_items.len().saturating_sub(1);
        let row = &mut self.list_row;
        let column = &mut self.list_column;
        match key {
            KeyCode::Up => *row = row.saturating_sub(1),
            KeyCode::Down => *row = (*row + 1).min(last_row),
            KeyCode::Left => *column = column.saturating_sub(1),
            KeyCode::Right => *column += 1,
            KeyCode::Home => *row = 0,
            KeyCode::End => *row = last_row,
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

    fn prepare_edits(&self) -> Result<Vec<CommitEdit>, EditError> {
        match &self.mode {
            Mode::EditSingleCommit(form) => Ok(form.prepare_edit()?.into_iter().collect()),
            Mode::EditMultipleMessage { .. } => self.message_edits(),
            Mode::EditMultipleDate { form, .. } => self.date_edits(form),
            Mode::ViewCommits => Ok(Vec::new()),
        }
    }

    fn message_edits(&self) -> Result<Vec<CommitEdit>, EditError> {
        let Some(filter) = self.message_form.compile_filter()? else {
            return Ok(Vec::new());
        };
        Ok(self
            .selected_commits()
            .filter_map(|commit| {
                let message = filter.changed_message(commit.message.as_deref())?;
                Some(CommitEdit {
                    id: commit.id,
                    message: Some(message.into_owned()),
                    dates: None,
                })
            })
            .collect())
    }

    fn date_edits(&self, form: &DateForm) -> Result<Vec<CommitEdit>, EditError> {
        let mut edits = Vec::new();
        for commit in self.selected_commits() {
            if let Some(dates) = form.changed_dates(commit)? {
                edits.push(CommitEdit {
                    id: commit.id,
                    message: None,
                    dates: Some(dates),
                });
            }
        }
        Ok(edits)
    }

    pub(super) fn confirm_rewrite(&mut self, plan: RewritePlan<'repository>, edit_count: usize) {
        if plan.is_empty() {
            self.show_alert("No changes to apply.".into());
            return;
        }
        let message = match &self.mode {
            Mode::EditSingleCommit(form) => {
                let id = form.commit.id.to_string();
                format!("Apply changes to commit {}?", &id[..8])
            }
            _ => {
                let unit = if edit_count == 1 { "commit" } else { "commits" };
                format!("Apply changes to {edit_count} {unit}?")
            }
        };
        self.dialog_scroll = 0;
        self.dialog = Some(Dialog::Confirm { plan, message });
    }

    pub(super) fn finish_rewrite(&mut self, commits: Result<Vec<CommitDetail>, Error>) {
        self.return_to_commit_list();
        match commits {
            Ok(commits) => {
                self.set_commits(commits);
                self.status = Some("Changes saved".into());
            }
            Err(error) => {
                self.show_alert(format!("Changes saved. Failed to reload commits: {error}"));
            }
        }
    }

    pub(super) fn show_alert(&mut self, message: String) {
        self.dialog_scroll = 0;
        self.dialog = Some(Dialog::Alert(message));
    }
}

pub(super) fn is_cancel_key(key: KeyEvent) -> bool {
    matches!(
        (key.modifiers, key.code),
        (_, KeyCode::Esc) | (KeyModifiers::CONTROL, KeyCode::Char('c' | 'C'))
    )
}
