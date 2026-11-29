use chrono::{DateTime, Utc};
use git2::Oid;

use super::*;

fn commit(id: u8, message: &str) -> CommitDetail {
    let date = DateTime::<Utc>::from_timestamp(1_000_000_000, 0).unwrap();
    CommitDetail {
        id: Oid::from_bytes(&[id; 20]).unwrap(),
        message: message.into(),
        date,
        author_timestamp: date.timestamp(),
    }
}

fn send_keys(app: &mut App, keys: &[KeyCode]) {
    for &key in keys {
        assert!(
            app.handle_key(KeyEvent::new(key, KeyModifiers::NONE))
                .is_none()
        );
    }
}

fn single_editor(app: &App) -> &SingleCommitForm {
    let Mode::EditSingleCommit(form) = &app.mode else {
        panic!("expected single edit mode");
    };
    form
}

#[test]
fn single_editor_uses_selected_commit_and_accepts_spaces() {
    let selected = commit(1, "selected");
    let mut app = App {
        commit_items: vec![
            CommitItem {
                selected: false,
                commit: selected.clone(),
            },
            CommitItem {
                selected: false,
                commit: commit(2, "under cursor"),
            },
        ],
        ..App::default()
    };
    send_keys(
        &mut app,
        &[
            KeyCode::Char(' '),
            KeyCode::Down,
            KeyCode::Enter,
            KeyCode::Enter,
        ],
    );
    assert!(single_editor(&app).prepare_edit().unwrap().is_none());

    send_keys(&mut app, &[KeyCode::Char(' '), KeyCode::Char('x')]);
    let edit = single_editor(&app).prepare_edit().unwrap().unwrap();
    assert_eq!(edit.id, selected.id);
    assert_eq!(edit.message.as_deref(), Some("selected x"));
    assert!(edit.dates.is_none());
}

#[test]
fn dialogs_consume_escape_and_enter_before_the_editor() {
    let mut app = App {
        commit_items: vec![CommitItem {
            selected: false,
            commit: commit(1, "message"),
        }],
        ..App::default()
    };
    send_keys(&mut app, &[KeyCode::Enter]);
    assert!(matches!(app.dialog, Some(Dialog::Alert(_))));
    send_keys(&mut app, &[KeyCode::Esc]);
    assert!(app.dialog.is_none());

    send_keys(&mut app, &[KeyCode::Char(' '), KeyCode::Enter]);
    assert!(matches!(app.dialog, Some(Dialog::EditMode(0))));
    send_keys(&mut app, &[KeyCode::Esc]);
    assert!(app.dialog.is_none());

    send_keys(&mut app, &[KeyCode::Enter, KeyCode::Enter]);
    assert!(matches!(app.mode, Mode::EditSingleCommit(_)));
    send_keys(&mut app, &[KeyCode::Esc]);
    assert!(matches!(app.mode, Mode::ViewCommits));
    assert!(matches!(
        app.handle_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE)),
        Some(Action::Quit)
    ));
}

#[test]
fn list_home_and_end_follow_the_current_mode() {
    let mut app = App {
        commit_items: (1..=3)
            .map(|id| CommitItem {
                selected: false,
                commit: commit(id, "message"),
            })
            .collect(),
        ..App::default()
    };
    let modes = [
        (Mode::ViewCommits, 0, 2),
        (
            Mode::EditMultipleMessage {
                focus: PaneFocus::List,
            },
            0,
            2,
        ),
        (
            Mode::EditMultipleDate {
                form: DateForm::default(),
                focus: PaneFocus::List,
            },
            1,
            1,
        ),
    ];
    for (mode, first, last) in modes {
        app.mode = mode;
        app.list_row = 1;
        send_keys(&mut app, &[KeyCode::Home]);
        assert_eq!(app.list_row, first, "Home in {:?}", app.mode);
        send_keys(&mut app, &[KeyCode::End]);
        assert_eq!(app.list_row, last, "End in {:?}", app.mode);
    }
}

#[test]
fn single_editor_moves_and_deletes_at_korean_character_boundaries() {
    let mut app = App {
        commit_items: vec![CommitItem {
            selected: true,
            commit: commit(1, "가나다"),
        }],
        ..App::default()
    };
    send_keys(
        &mut app,
        &[
            KeyCode::Enter,
            KeyCode::Enter,
            KeyCode::Home,
            KeyCode::Right,
            KeyCode::Delete,
            KeyCode::Char('한'),
            KeyCode::End,
            KeyCode::Backspace,
        ],
    );
    let edit = single_editor(&app).prepare_edit().unwrap().unwrap();
    assert_eq!(edit.message.as_deref(), Some("가한"));
}
