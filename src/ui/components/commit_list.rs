use std::borrow::Cow;

use chrono::{DateTime, Utc};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint::Ratio, Layout, Rect},
    style::{Color, Style},
    symbols::scrollbar,
    text::Line,
    widgets::{Block, Borders, List, ListItem, Scrollbar, ScrollbarOrientation, ScrollbarState},
};

use crate::ui::{App, CommitItem, Mode, types::PaneFocus};

const NON_UTF8_MESSAGE: &str = "<non-UTF-8 message>";

pub(super) fn render(app: &App, frame: &mut Frame, area: Rect) -> usize {
    let commit_count = app.commit_items.len();
    let row_capacity = usize::from(area.height.saturating_sub(2));
    let first_row = app.list_row.min(commit_count.saturating_sub(row_capacity));
    let rows = &app.commit_items[first_row..(first_row + row_capacity).min(commit_count)];

    let (before_area, after_area, pane_width) = if matches!(app.mode, Mode::ViewCommits) {
        (area, None, area.width)
    } else {
        let [before, after] = Layout::horizontal([Ratio(1, 2); 2]).areas(area);
        (before, Some(after), area.width / 2)
    };
    let width = usize::from(pane_width.saturating_sub(4));
    let before_lines: Vec<_> = rows
        .iter()
        .map(|item| {
            let commit = &item.commit;
            format!(
                " ({}){}",
                &commit.id.to_string()[..8],
                date_message_line(
                    Some(commit.committer_date),
                    commit.message.as_deref().unwrap_or(NON_UTF8_MESSAGE)
                )
            )
        })
        .collect();
    let content_width = before_lines
        .iter()
        .map(|text| text.chars().count())
        .max()
        .unwrap_or(0);
    let column = app.list_column.min(content_width.saturating_sub(width));

    let list_focused = after_area.is_none() || app.mode.focused_pane() == Some(PaneFocus::List);
    let viewport = ListViewport {
        column,
        width,
        focused_row: list_focused.then_some(app.list_row - first_row),
    };
    let before_items: Vec<_> = rows
        .iter()
        .zip(before_lines)
        .enumerate()
        .map(|(index, (item, line))| viewport.item(index, item.selected, false, &line))
        .collect();

    let block = match after_area {
        Some(_) => list_block(" Before ").border_style(Style::default().fg(if list_focused {
            Color::Yellow
        } else {
            Color::White
        })),
        None => list_block(" Commits "),
    };
    frame.render_widget(List::new(before_items).block(block), before_area);

    let mut vertical = ScrollbarState::new(commit_count)
        .viewport_content_length(row_capacity)
        .position(app.list_row);
    frame.render_stateful_widget(
        Scrollbar::new(ScrollbarOrientation::VerticalRight)
            .symbols(scrollbar::VERTICAL)
            .begin_symbol(None)
            .track_symbol(None)
            .end_symbol(None),
        before_area,
        &mut vertical,
    );
    if content_width > width {
        let mut horizontal = ScrollbarState::new(content_width)
            .viewport_content_length(width)
            .position(column);
        frame.render_stateful_widget(
            Scrollbar::new(ScrollbarOrientation::HorizontalBottom)
                .symbols(scrollbar::HORIZONTAL)
                .begin_symbol(None)
                .track_symbol(None)
                .end_symbol(None),
            before_area,
            &mut horizontal,
        );
    }

    if let Some(area) = after_area {
        render_preview(app, frame, area, rows, &viewport);
    }
    column
}

struct ListViewport {
    column: usize,
    width: usize,
    focused_row: Option<usize>,
}

impl ListViewport {
    fn item(&self, index: usize, selected: bool, changed: bool, line: &str) -> ListItem<'static> {
        let (background, foreground) = if Some(index) == self.focused_row {
            (Color::Yellow, Color::Black)
        } else if changed {
            (Color::Green, Color::Black)
        } else if selected {
            (Color::Blue, Color::White)
        } else {
            (Color::Reset, Color::Reset)
        };
        let text: String = line.chars().skip(self.column).take(self.width).collect();
        ListItem::new(Line::from(text).style(Style::default().bg(background).fg(foreground)))
    }
}

fn render_preview(
    app: &App,
    frame: &mut Frame,
    area: Rect,
    rows: &[CommitItem],
    viewport: &ListViewport,
) {
    let filter = if matches!(app.mode, Mode::EditMultipleMessage { .. }) {
        app.message_form.compile_filter().ok().flatten()
    } else {
        None
    };
    let items: Vec<_> = rows
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let commit = &item.commit;
            let original = commit.message.as_deref().unwrap_or(NON_UTF8_MESSAGE);
            let mut date = Some(commit.committer_date);
            let mut message = Cow::Borrowed(original);
            let mut changed = false;
            if item.selected {
                if let Mode::EditMultipleDate { form, .. } = &app.mode {
                    match form.changed_dates(commit) {
                        Ok(Some(dates)) => {
                            changed = true;
                            date = Some(dates.committer);
                            if dates.committer == commit.committer_date {
                                message = Cow::Owned(format!("(author date changed) {original}"));
                            }
                        }
                        Ok(None) => {}
                        Err(_) => {
                            changed = true;
                            date = None;
                        }
                    }
                } else if let Some(replacement) = filter
                    .as_ref()
                    .and_then(|filter| filter.changed_message(commit.message.as_deref()))
                {
                    message = replacement;
                    changed = true;
                }
            }

            let line = date_message_line(date, &message);
            viewport.item(index, item.selected, changed, &line)
        })
        .collect();
    let block =
        list_block(" After ").border_style(Style::default().fg(Color::Green).bg(Color::Reset));
    frame.render_widget(List::new(items).block(block), area);
}

fn date_message_line(date: Option<DateTime<Utc>>, message: &str) -> String {
    let date = date
        .map(|date| date.format("%b %d %Y %H:%M:%S").to_string())
        .unwrap_or_else(|| "Date out of range".into());
    format!(" {date} | {message}")
}

fn list_block(title: &'static str) -> Block<'static> {
    Block::new()
        .borders(Borders::ALL)
        .title(title)
        .title_alignment(Alignment::Center)
}

pub(super) fn render_selection_count(frame: &mut Frame, area: Rect, selected_count: usize) {
    frame.render_widget(
        Line::from(if selected_count == 0 {
            "No commits selected.".to_string()
        } else {
            format!("{selected_count} commit(s) selected.")
        })
        .centered(),
        area,
    );
}
