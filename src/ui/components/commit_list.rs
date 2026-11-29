use std::borrow::Cow;

use chrono::{DateTime, Utc};
use ratatui::{
    Frame,
    layout::{Constraint::Ratio, Layout, Rect},
    style::{Color, Style},
    text::Line,
    widgets::{Block, Borders, List, ListItem, Paragraph, Wrap},
};

use super::{ListScroll, text};
use crate::git::CommitDetail;
use crate::ui::{
    App, Mode,
    forms::{DateForm, MessageFilter},
    types::PaneFocus,
};

const NON_UTF8_MESSAGE: &str = "<non-UTF-8 message>";
const ROW_MARKERS_WIDTH: usize = 4;

pub(super) enum Preview<'a> {
    Message(Option<&'a MessageFilter<'a>>),
    Date(&'a DateForm),
}

struct Row {
    before: String,
    after: String,
    selected: bool,
    changed: bool,
}

pub(super) fn render(
    app: &App,
    frame: &mut Frame,
    area: Rect,
    preview: Option<Preview<'_>>,
) -> ListScroll {
    let (before_area, after_area) = match preview {
        None => (area, None),
        Some(_) => {
            let halves = [Ratio(1, 2); 2];
            let [before, after] = if area.width >= 76 {
                Layout::horizontal(halves).areas(area)
            } else {
                Layout::vertical(halves).areas(area)
            };
            (before, Some(after))
        }
    };

    let row_capacity = usize::from(
        before_area
            .height
            .min(after_area.unwrap_or(before_area).height)
            .saturating_sub(2),
    )
    .max(1);
    let last_top = app.commit_items.len().saturating_sub(row_capacity);
    let top = app
        .list_top
        .clamp(app.list_row.saturating_sub(row_capacity - 1), app.list_row)
        .min(last_top);
    let last_row = (top + row_capacity).min(app.commit_items.len());
    let rows: Vec<_> = app.commit_items[top..last_row]
        .iter()
        .map(|item| render_row(&item.commit, item.selected, preview.as_ref()))
        .collect();

    let width = usize::from(
        before_area
            .width
            .min(after_area.unwrap_or(before_area).width)
            .saturating_sub(2),
    )
    .saturating_sub(ROW_MARKERS_WIDTH);
    let content_width = rows
        .iter()
        .flat_map(|row| [&row.before, &row.after])
        .map(|line| text::width(line))
        .max()
        .unwrap_or(0);
    let last_column = content_width.saturating_sub(width);
    let column = app.list_column.min(last_column);

    let focused =
        matches!(app.mode, Mode::ViewCommits) || app.mode.focused_pane() == Some(PaneFocus::List);
    let viewport = Viewport {
        column,
        width,
        focused_row: focused.then_some(app.list_row - top),
    };
    let (before_title, after_title) = match preview {
        Some(Preview::Date(_)) => (
            format!("Before (UTC) · {} selected", app.count_selected_commits()),
            "After (UTC)",
        ),
        Some(Preview::Message(_)) => (
            format!("Before · {} selected", app.count_selected_commits()),
            "After",
        ),
        None => ("Commits".to_owned(), ""),
    };

    let scroll_hint: String = [
        (top > 0, '↑'),
        (top < last_top, '↓'),
        (column > 0, '←'),
        (column < last_column, '→'),
    ]
    .into_iter()
    .filter_map(|(show, arrow)| show.then_some(arrow))
    .collect();
    let mut before = list_block(&before_title);
    if !scroll_hint.is_empty() {
        before = before.title_bottom(Line::from(format!(" {scroll_hint} ")).right_aligned());
    }
    if rows.is_empty() {
        frame.render_widget(
            Paragraph::new("No commits yet.")
                .block(before)
                .wrap(Wrap { trim: true }),
            before_area,
        );
    } else {
        let items = rows
            .iter()
            .enumerate()
            .map(|(index, row)| viewport.item(index, &row.before, row.selected, false));
        frame.render_widget(List::new(items).block(before), before_area);
    }
    if let Some(area) = after_area {
        let items = rows
            .iter()
            .enumerate()
            .map(|(index, row)| viewport.item(index, &row.after, row.selected, row.changed));
        frame.render_widget(List::new(items).block(list_block(after_title)), area);
    }

    ListScroll { top, column }
}

struct Viewport {
    column: usize,
    width: usize,
    focused_row: Option<usize>,
}

impl Viewport {
    fn item(&self, index: usize, text: &str, selected: bool, changed: bool) -> ListItem<'static> {
        let focused = Some(index) == self.focused_row;
        let marker = if focused { '>' } else { ' ' };
        let selection = if selected { '*' } else { ' ' };
        let change = if changed { '+' } else { ' ' };
        let line = text::window(text, self.column, self.width);
        let style = if focused {
            Style::default().fg(Color::Yellow)
        } else if changed {
            Style::default().fg(Color::Green)
        } else {
            Style::default()
        };
        ListItem::new(Line::styled(
            format!("{marker}{selection}{change} {line}"),
            style,
        ))
    }
}

fn render_row(commit: &CommitDetail, selected: bool, preview: Option<&Preview<'_>>) -> Row {
    let message = commit.message.as_deref().unwrap_or(NON_UTF8_MESSAGE);
    let subject = subject(message);
    let (before, after, changed) = match preview {
        None => {
            let branches = if commit.branch_names.is_empty() {
                String::new()
            } else {
                format!("[{}] ", commit.branch_names.join(", "))
            };
            (
                format!("({}) {branches}{subject}", &commit.id.to_string()[..8]),
                String::new(),
                false,
            )
        }
        Some(Preview::Message(filter)) => {
            let changed = filter
                .filter(|_| selected)
                .and_then(|filter| filter.changed_message(commit.message.as_deref()));
            let after = changed.as_deref().unwrap_or(message);
            (
                message_preview(message),
                message_preview(after),
                changed.is_some(),
            )
        }
        Some(Preview::Date(form)) => {
            let original = || {
                format!(
                    "{} {subject}",
                    commit.committer_date.format("%Y-%m-%d %H:%M:%S")
                )
            };
            match if selected {
                form.changed_dates(commit)
            } else {
                Ok(None)
            } {
                Ok(Some(dates)) if dates.committer == commit.committer_date => (
                    format!("Author {} {subject}", format_utc(commit.author_timestamp)),
                    format!(
                        "Author {} {subject}",
                        dates.author.format("%Y-%m-%d %H:%M:%S")
                    ),
                    true,
                ),
                Ok(Some(dates)) => (
                    original(),
                    format!("{} {subject}", dates.committer.format("%Y-%m-%d %H:%M:%S")),
                    true,
                ),
                Ok(None) => {
                    let line = original();
                    (line.clone(), line, false)
                }
                Err(_) => (original(), "Date out of range".into(), true),
            }
        }
    };
    Row {
        before: text::display(&before).into_owned(),
        after: text::display(&after).into_owned(),
        selected,
        changed,
    }
}

fn subject(message: &str) -> Cow<'_, str> {
    let first = message.lines().next().unwrap_or_default();
    if first.is_empty() {
        Cow::Borrowed("(empty message)")
    } else {
        text::display(first)
    }
}

fn message_preview(message: &str) -> String {
    if message.is_empty() {
        "(empty message)".into()
    } else {
        message.replace('\n', " ↵ ")
    }
}

fn format_utc(timestamp: i64) -> String {
    DateTime::<Utc>::from_timestamp(timestamp, 0).map_or_else(
        || "Date out of range".into(),
        |date| date.format("%Y-%m-%d %H:%M:%S").to_string(),
    )
}

fn list_block(title: &str) -> Block<'_> {
    Block::new()
        .borders(Borders::ALL)
        .title(format!(" {title} "))
}
