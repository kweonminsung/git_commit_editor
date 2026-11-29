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

pub(super) fn draw(app: &App, frame: &mut Frame) -> DrawState {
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
                "Space Select  Enter Edit F1 Help"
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
            (None, footer, "Enter Review  Tab Field  F1 Help")
        }
        Mode::EditMultipleMessage { focus } => {
            let [list, form, footer] =
                Layout::vertical([Fill(1), Length(3), Length(1)]).areas(area);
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
            } else {
                "Tab Focus  Enter Review  F1 Help"
            };
            (
                Some(commit_list::render(app, frame, list, Some(preview))),
                footer,
                label,
            )
        }
        Mode::EditMultipleDate { form, focus } => {
            let [list, controls, footer] = Layout::vertical([
                Fill(1),
                Length(controls::date_height(area.width)),
                Length(1),
            ])
            .areas(area);
            controls::render_date(form, *focus == PaneFocus::Form, frame, controls);
            (
                Some(commit_list::render(
                    app,
                    frame,
                    list,
                    Some(Preview::Date(form)),
                )),
                footer,
                "Tab Focus  Enter Review  F1 Help",
            )
        }
    };
    frame.render_widget(Line::from(label), footer);
    DrawState {
        usable: true,
        list,
        dialog_max_scroll: popup::render(app, frame),
    }
}

fn render_details(app: &App, frame: &mut Frame, area: Rect) {
    let details = if let Some(status) = &app.status {
        status.clone()
    } else if let Some(item) = app.commit_items.get(app.list_row) {
        let date = item.commit.committer_date;
        if area.width >= 44 {
            format!(
                "{} selected  ·  {} UTC",
                app.count_selected_commits(),
                date.format("%Y-%m-%d %H:%M:%S")
            )
        } else {
            format!(
                "{} selected  ·  {} UTC",
                app.count_selected_commits(),
                date.format("%Y-%m-%d")
            )
        }
    } else {
        return;
    };
    frame.render_widget(Line::from(details), area);
}
