use std::borrow::Cow;

use chrono::{DateTime, Utc};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint::Ratio, Layout, Rect},
    style::{Color, Style},
    text::Line,
    widgets::{Block, Borders, List, ListItem, Paragraph, Wrap},
};

use super::super::{
    App, CommitItem, Mode,
    forms::{DateForm, MessageFilter},
    types::PaneFocus,
};
use super::{ListScroll, text};

const NON_UTF8_MESSAGE: &str = "<non-UTF-8 message>";
const ROW_PADDING: &str = " ";
const SIDE_BY_SIDE_WIDTH: u16 = 76;
pub(super) const DATE_COLUMN_WIDTH: u16 = 76;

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
    frame: &mut Frame,
    area: Rect,
    app: &App<'_>,
    preview: Option<Preview<'_>>,
) -> ListScroll {
    let (before_area, after_area) = match preview {
        None => (area, None),
        Some(_) => {
            let halves = [Ratio(1, 2); 2];
            let [before_area, after_area] = if area.width >= SIDE_BY_SIDE_WIDTH || area.height < 6 {
                Layout::horizontal(halves).areas(area)
            } else {
                Layout::vertical(halves).areas(area)
            };
            (before_area, Some(after_area))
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
    let show_date = preview.is_none() && before_area.width >= DATE_COLUMN_WIDTH;
    let rows: Vec<_> = app.commit_items[top..last_row]
        .iter()
        .map(|item| render_row(item, show_date, preview.as_ref()))
        .collect();

    let width = usize::from(
        before_area
            .width
            .min(after_area.unwrap_or(before_area).width)
            .saturating_sub(2),
    )
    .saturating_sub(ROW_PADDING.len() * 2);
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
        Some(Preview::Date(_)) => ("Before (UTC)", "After (UTC)"),
        Some(Preview::Message(_)) => ("Before", "After"),
        None if show_date => ("Commits (UTC)", ""),
        None => ("Commits", ""),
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
    let mut before = list_block(before_title);
    if after_area.is_some() {
        before = before.border_style(Style::default().fg(if focused {
            Color::Yellow
        } else {
            Color::White
        }));
    }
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
            .map(|(index, row)| viewport.item(index, row, PreviewSide::Before));
        frame.render_widget(List::new(items).block(before), before_area);
    }
    if let Some(after_area) = after_area {
        let items = rows
            .iter()
            .enumerate()
            .map(|(index, row)| viewport.item(index, row, PreviewSide::After));
        let after = list_block(after_title).border_style(Style::default().fg(Color::Green));
        frame.render_widget(List::new(items).block(after), after_area);
    }

    ListScroll { top, column }
}

struct Viewport {
    column: usize,
    width: usize,
    focused_row: Option<usize>,
}

enum PreviewSide {
    Before,
    After,
}

impl Viewport {
    fn item(&self, index: usize, row: &Row, side: PreviewSide) -> ListItem<'static> {
        let (text, changed) = match side {
            PreviewSide::Before => (&row.before, false),
            PreviewSide::After => (&row.after, row.changed),
        };
        let (background, foreground) = if Some(index) == self.focused_row {
            (Color::Yellow, Color::Black)
        } else if changed {
            (Color::Green, Color::Black)
        } else if row.selected {
            (Color::Blue, Color::White)
        } else {
            (Color::Reset, Color::Reset)
        };
        let line = text::window(text, self.column, self.width);
        ListItem::new(format!("{ROW_PADDING}{line}"))
            .style(Style::default().bg(background).fg(foreground))
    }
}

fn render_row(item: &CommitItem, show_date: bool, preview: Option<&Preview<'_>>) -> Row {
    let commit = &item.commit;
    let selected = item.selected;
    let message = commit.message.as_deref().unwrap_or(NON_UTF8_MESSAGE);
    let subject = subject(message);
    let (before, after, changed) = match preview {
        None => {
            let branches = if commit.branch_names.is_empty() {
                String::new()
            } else {
                format!("[{}] ", commit.branch_names.join(", "))
            };
            let id = commit.id.to_string();
            let date = if show_date {
                format!("{} | ", commit.committer_date.format("%b %d %Y %H:%M:%S"))
            } else {
                String::new()
            };
            (
                format!("({}) {date}{branches}{subject}", &id[..8]),
                String::new(),
                false,
            )
        }
        Some(Preview::Message(filter)) => {
            let changed_message = filter
                .filter(|_| selected)
                .and_then(|filter| filter.changed_message(commit.message.as_deref()));
            let after = changed_message.as_deref().unwrap_or(message);
            (
                message_preview(message),
                message_preview(after),
                changed_message.is_some(),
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
        .title_alignment(Alignment::Center)
}
