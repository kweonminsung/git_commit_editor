use chrono::{DateTime, Utc};
use gitedit::CommitDetail;
use ratatui::{Terminal, backend::TestBackend, style::Color};

use super::super::{
    app::Dialog,
    forms::{MessageField, SingleCommitForm},
};
use super::*;

fn commit(id: u8, message: &str) -> CommitDetail {
    let date = DateTime::<Utc>::from_timestamp(1_000_000_000, 0).unwrap();
    CommitDetail {
        id: format!("{id:02x}").repeat(20).parse().unwrap(),
        branch_names: Vec::new(),
        message: Some(message.into()),
        committer_date: date,
        author_timestamp: date.timestamp(),
    }
}

fn screen(app: &App<'_>, columns: u16, rows: u16) -> (String, RenderState) {
    let mut terminal = Terminal::new(TestBackend::new(columns, rows)).unwrap();
    let mut state = None;
    terminal
        .draw(|frame| state = Some(super::render(frame, app)))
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
    assert!(state.list_scroll.unwrap().column > 80);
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
    assert!(
        view.contains("(01010101)") && view.contains(" | message 1"),
        "{view}"
    );
    assert_eq!(state.list_scroll.unwrap().top, 0);
}

#[test]
fn commit_rows_use_background_highlights_with_one_cell_of_padding() {
    let mut app = App::default();
    app.set_commits(vec![
        commit(1, "selected"),
        commit(2, "plain"),
        commit(3, "focused"),
    ]);
    app.commit_items[0].selected = true;
    app.commit_items[2].selected = true;

    let mut terminal = Terminal::new(TestBackend::new(32, 10)).unwrap();
    terminal
        .draw(|frame| {
            super::render(frame, &app);
        })
        .unwrap();
    let buffer = terminal.backend().buffer();
    assert_eq!(buffer[(1, 1)].symbol(), " ");
    assert_eq!(buffer[(2, 1)].symbol(), "(");
    assert_eq!(buffer[(2, 1)].fg, Color::White);
    assert_eq!(buffer[(30, 1)].bg, Color::Blue);
    assert_eq!(buffer[(2, 2)].bg, Color::Reset);
    assert_eq!(buffer[(2, 3)].fg, Color::Black);
    assert_eq!(buffer[(30, 3)].bg, Color::Yellow);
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
        "Before",
        "After",
        "fix: orig",
        "│ new text",
        "Case",
        "Replaced By",
    ] {
        assert!(
            view.contains(expected),
            "{expected:?} missing from:\n{view}"
        );
    }
    assert!(
        view.lines().any(|line| {
            line.contains("Filter by")
                && line.contains("Replaced By")
                && line.matches('┌').count() == 2
        }),
        "{view}"
    );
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
    assert!(view.contains("-TAIL│"), "{view}");
    assert!(
        view.lines().any(|line| {
            line.contains("Date") && line.contains("Time") && line.matches('┌').count() == 2
        }),
        "{view}"
    );
}

#[test]
fn date_editor_keeps_all_six_boxes_in_a_short_window() {
    let app = App {
        mode: Mode::EditMultipleDate {
            form: Default::default(),
            focus: PaneFocus::Form,
        },
        ..App::default()
    };
    let (view, _) = screen(&app, 32, 10);
    assert!(
        view.lines().any(|line| {
            line.contains("Min") && line.contains("Sec") && line.matches('┌').count() == 6
        }),
        "{view}"
    );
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
