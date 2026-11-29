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

pub(super) struct RenderState {
    pub(super) usable: bool,
    pub(super) list_scroll: Option<ListScroll>,
    pub(super) dialog_max_scroll: usize,
}

pub(super) fn render(frame: &mut Frame, app: &App<'_>) -> RenderState {
    let area = frame.area();
    if area.width < MIN_WIDTH || area.height < MIN_HEIGHT {
        let message = format!("Terminal too small.\nNeed {MIN_WIDTH}×{MIN_HEIGHT}.\nEsc to quit.");
        frame.render_widget(Paragraph::new(message).wrap(Wrap { trim: true }), area);
        return RenderState {
            usable: false,
            list_scroll: None,
            dialog_max_scroll: 0,
        };
    }

    let (list_scroll, footer, label) = match &app.mode {
        Mode::ViewCommits => {
            let [list, details, footer] =
                Layout::vertical([Fill(1), Length(1), Length(1)]).areas(area);
            render_details(frame, details, app);
            let label = if app.commit_items.is_empty() {
                "Esc Quit  F1 Help"
            } else {
                "View Mode | F1 Help"
            };
            (
                Some(commit_list::render(frame, list, app, None)),
                footer,
                label,
            )
        }
        Mode::EditSingleCommit(form) => {
            let [content, footer] = Layout::vertical([Fill(1), Length(1)]).areas(area);
            controls::render_single(frame, content, form);
            let label = if area.width >= 38 {
                "Edit Single Commit Mode | F1 Help"
            } else {
                "Edit Single Commit | F1 Help"
            };
            (None, footer, label)
        }
        Mode::EditMultipleMessage { focus } => {
            let [list, form_area, footer] =
                Layout::vertical([Fill(1), Length(controls::MESSAGE_HEIGHT), Length(1)])
                    .areas(area);
            let filter = app.message_form.compile_filter();
            controls::render_message(
                frame,
                form_area,
                &app.message_form,
                *focus == PaneFocus::Form,
                filter.is_err(),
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
                Some(commit_list::render(frame, list, app, Some(preview))),
                footer,
                label,
            )
        }
        Mode::EditMultipleDate { form, focus } => {
            let [list, form_area, footer] =
                Layout::vertical([Fill(1), Length(controls::DATE_HEIGHT), Length(1)]).areas(area);
            controls::render_date(frame, form_area, form, *focus == PaneFocus::Form);
            let label = if area.width >= 42 {
                "Edit Multiple Date Mode | F1 Help"
            } else {
                "Edit Dates | F1 Help"
            };
            (
                Some(commit_list::render(
                    frame,
                    list,
                    app,
                    Some(Preview::Date(form)),
                )),
                footer,
                label,
            )
        }
    };
    frame.render_widget(Line::from(label).centered(), footer);
    RenderState {
        usable: true,
        list_scroll,
        dialog_max_scroll: popup::render(frame, app),
    }
}

fn render_details(frame: &mut Frame, area: Rect, app: &App<'_>) {
    let details = if let Some(status) = &app.status {
        status.clone()
    } else if let Some(item) = app.commit_items.get(app.list_row) {
        let selected_count = app.count_selected_commits();
        if area.width < commit_list::DATE_COLUMN_WIDTH {
            format!(
                "{selected_count} selected · {} UTC",
                item.commit.committer_date.format("%Y-%m-%d")
            )
        } else {
            match selected_count {
                0 => "No commits selected.".into(),
                1 => "1 commit selected.".into(),
                _ => format!("{selected_count} commits selected."),
            }
        }
    } else {
        return;
    };
    frame.render_widget(Line::from(details).centered(), area);
}
