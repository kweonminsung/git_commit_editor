use chrono::{DateTime, Utc};
use git2::Oid;
use ratatui::{Terminal, backend::TestBackend};

use super::*;
use crate::git::CommitDetail;
use crate::ui::{
    app::Dialog,
    forms::{MessageField, SingleCommitForm},
};

fn commit(id: u8, message: &str) -> CommitDetail {
    let date = DateTime::<Utc>::from_timestamp(1_000_000_000, 0).unwrap();
    CommitDetail {
        id: Oid::from_bytes(&[id; 20]).unwrap(),
        branch_names: Vec::new(),
        message: Some(message.into()),
        committer_date: date,
        author_timestamp: date.timestamp(),
    }
}

fn screen(app: &App, columns: u16, rows: u16) -> (String, DrawState) {
    let mut terminal = Terminal::new(TestBackend::new(columns, rows)).unwrap();
    let mut state = None;
    terminal
        .draw(|frame| state = Some(super::draw(app, frame)))
        .unwrap();
    (terminal.backend().to_string(), state.unwrap())
}

#[test]
fn long_subject_scrolls_by_display_cells() {
    let mut app = App::default();
    app.set_commits(vec![commit(1, &format!("{}-TAIL", "한글".repeat(50)))]);
    app.list_column = usize::MAX;
    let (view, state) = screen(&app, 80, 24);
    assert!(view.contains("-TAIL"), "{view}");
    assert!(state.list.unwrap().column > 80);
}

#[test]
fn list_keeps_its_first_row_while_moving_inside_the_viewport() {
    let mut app = App::default();
    app.set_commits(
        (1..=15)
            .map(|id| commit(id, &format!("message {id}")))
            .collect(),
    );
    app.list_row = 1;
    let (view, state) = screen(&app, 80, 12);
    assert!(view.contains("(01010101) message 1"), "{view}");
    assert_eq!(state.list.unwrap().top, 0);
}

#[test]
fn narrow_batch_preview_shows_both_rows_and_scrolls_to_the_replacement() {
    let mut app = App::default();
    app.set_commits(vec![commit(1, "fix: original")]);
    app.commit_items[0].selected = true;
    app.mode = Mode::EditMultipleMessage {
        focus: PaneFocus::Form,
    };
    app.message_form.focus = MessageField::Before;
    app.message_form.paste("fix: original");
    app.message_form.focus = MessageField::After;
    app.message_form
        .paste(&format!("{}-END", "new text ".repeat(8)));

    let (view, state) = screen(&app, 32, 10);
    for expected in [
        "Before · 1 selected",
        "After",
        "fix: original",
        "*+ new text",
        "Case",
        ">Replace",
    ] {
        assert!(
            view.contains(expected),
            "{expected:?} missing from:\n{view}"
        );
    }
    assert!(state.usable);

    app.list_column = usize::MAX;
    assert!(screen(&app, 32, 10).0.contains("-END"));
}

#[test]
fn multiline_editor_keeps_body_and_cursor_visible() {
    let app = App {
        mode: Mode::EditSingleCommit(SingleCommitForm::new(commit(
            1,
            &format!("Subject\n\n{}-TAIL", "한글".repeat(30)),
        ))),
        ..App::default()
    };
    let (view, _) = screen(&app, 32, 10);
    assert!(view.contains("Subject"), "{view}");
    assert!(view.contains("-TAIL▏"), "{view}");
}

#[test]
fn narrow_alert_keeps_its_dismissal_hint_and_scrolls() {
    let mut app = App {
        dialog: Some(Dialog::Alert("First line\n".repeat(12) + "Final detail")),
        ..App::default()
    };
    let (view, state) = screen(&app, 32, 10);
    assert!(
        view.contains("First line") && view.contains("Esc Close"),
        "{view}"
    );
    assert!(state.dialog_max_scroll > 0);

    app.dialog_scroll = state.dialog_max_scroll;
    let (view, _) = screen(&app, 32, 10);
    assert!(
        view.contains("Final detail") && view.contains("Esc Close"),
        "{view}"
    );
}

#[test]
fn very_small_terminal_displays_resize_instructions() {
    let (view, state) = screen(&App::default(), 24, 8);
    assert!(!state.usable);
    assert!(view.contains("Need 32×10."), "{view}");
}
