mod commit_list;
mod controls;
mod popup;

use ratatui::{
    Frame,
    layout::{
        Constraint::{Fill, Length},
        Layout, Rect,
    },
    text::Line,
};

use super::{App, Mode};

pub(super) fn draw(app: &App, frame: &mut Frame) -> Option<usize> {
    let vertical = Layout::vertical([
        Fill(1),
        if matches!(app.mode, Mode::ViewCommits) {
            Length(1)
        } else {
            Length(0)
        },
        match &app.mode {
            Mode::EditMultipleMessage { .. } | Mode::EditMultipleDate { .. } => Length(7),
            Mode::EditSingleCommit(_) | Mode::ViewCommits => Length(0),
        },
        Length(1),
    ]);

    let [list_area, info_area, control_area, footer_area] = vertical.areas(frame.area());
    let column = match &app.mode {
        Mode::ViewCommits => {
            let column = commit_list::render(app, frame, list_area);
            commit_list::render_selection_count(frame, info_area, app.count_selected_commits());
            Some(column)
        }
        Mode::EditMultipleMessage { .. } | Mode::EditMultipleDate { .. } => {
            let column = commit_list::render(app, frame, list_area);
            controls::render_batch(app, frame, control_area);
            Some(column)
        }
        Mode::EditSingleCommit(form) => {
            controls::render_single(form, frame, list_area);
            None
        }
    };
    render_footer_area(app, frame, footer_area);
    popup::render_popups(app, frame);
    column
}

fn render_footer_area(app: &App, frame: &mut Frame, area: Rect) {
    let mode_name = app.mode.display_name();
    let footer_text = format!("{mode_name} Mode | Ctrl+h to show keys");

    frame.render_widget(Line::from(footer_text).centered(), area);
}
