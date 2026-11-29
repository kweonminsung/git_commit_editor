mod commit_list;
mod controls;
mod popup;
#[cfg(test)]
mod tests;
mod text;

use ratatui::{
    Frame,
    layout::{
        Constraint::{Fill, Length},
        Layout, Rect,
    },
    text::Line,
    widgets::{Paragraph, Wrap},
};

use super::{App, Mode, types::PaneFocus};
use commit_list::Preview;

const MIN_WIDTH: u16 = 32;
const MIN_HEIGHT: u16 = 10;

pub(super) struct ListScroll {
    pub(super) top: usize,
    pub(super) column: usize,
}

pub(super) struct DrawState {
    pub(super) usable: bool,
    pub(super) list: Option<ListScroll>,
    pub(super) dialog_max_scroll: usize,
}

pub(super) fn draw(app: &App<'_>, frame: &mut Frame) -> DrawState {
    let area = frame.area();
    if area.width < MIN_WIDTH || area.height < MIN_HEIGHT {
        let message = format!("Terminal too small.\nNeed {MIN_WIDTH}×{MIN_HEIGHT}.\nEsc to quit.");
        frame.render_widget(Paragraph::new(message).wrap(Wrap { trim: true }), area);
        return DrawState {
            usable: false,
            list: None,
            dialog_max_scroll: 0,
        };
    }

    let (list, footer, label) = match &app.mode {
        Mode::ViewCommits => {
            let [list, details, footer] =
                Layout::vertical([Fill(1), Length(1), Length(1)]).areas(area);
            render_details(app, frame, details);
            let label = if app.commit_items.is_empty() {
                "Esc Quit  F1 Help"
            } else {
                "View Mode | F1 Help"
            };
            (
                Some(commit_list::render(app, frame, list, None)),
                footer,
                label,
            )
        }
        Mode::EditSingleCommit(form) => {
            let [content, footer] = Layout::vertical([Fill(1), Length(1)]).areas(area);
            controls::render_single(form, frame, content);
            let label = if area.width >= 38 {
                "Edit Single Commit Mode | F1 Help"
            } else {
                "Edit Single Commit | F1 Help"
            };
            (None, footer, label)
        }
        Mode::EditMultipleMessage { focus } => {
            let [list, form, footer] =
                Layout::vertical([Fill(1), Length(controls::MESSAGE_HEIGHT), Length(1)])
                    .areas(area);
            let filter = app.message_form.compile_filter();
            controls::render_message(
                &app.message_form,
                *focus == PaneFocus::Form,
                filter.is_err(),
                frame,
                form,
            );
            let preview = Preview::Message(filter.as_ref().ok().and_then(Option::as_ref));
            let label = if filter.is_err() {
                "Invalid regex  Enter Details"
            } else if area.width >= 42 {
                "Edit Multiple Message Mode | F1 Help"
            } else {
                "Edit Messages | F1 Help"
            };
            (
                Some(commit_list::render(app, frame, list, Some(preview))),
                footer,
                label,
            )
        }
        Mode::EditMultipleDate { form, focus } => {
            let [list, controls, footer] =
                Layout::vertical([Fill(1), Length(controls::DATE_HEIGHT), Length(1)]).areas(area);
            controls::render_date(form, *focus == PaneFocus::Form, frame, controls);
            let label = if area.width >= 42 {
                "Edit Multiple Date Mode | F1 Help"
            } else {
                "Edit Dates | F1 Help"
            };
            (
                Some(commit_list::render(
                    app,
                    frame,
                    list,
                    Some(Preview::Date(form)),
                )),
                footer,
                label,
            )
        }
    };
    frame.render_widget(Line::from(label).centered(), footer);
    DrawState {
        usable: true,
        list,
        dialog_max_scroll: popup::render(app, frame),
    }
}

fn render_details(app: &App<'_>, frame: &mut Frame, area: Rect) {
    let details = if let Some(status) = &app.status {
        status.clone()
    } else if let Some(item) = app.commit_items.get(app.list_row) {
        let selected = app.count_selected_commits();
        if area.width < commit_list::DATE_COLUMN_WIDTH {
            format!(
                "{selected} selected · {} UTC",
                item.commit.committer_date.format("%Y-%m-%d")
            )
        } else {
            match selected {
                0 => "No commits selected.".into(),
                1 => "1 commit selected.".into(),
                _ => format!("{selected} commits selected."),
            }
        }
    } else {
        return;
    };
    frame.render_widget(Line::from(details).centered(), area);
}
