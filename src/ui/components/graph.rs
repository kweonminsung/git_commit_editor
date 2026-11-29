use std::borrow::Cow;

use chrono::{DateTime, Utc};
use ratatui::{
    Frame,
    layout::{
        Alignment,
        Constraint::{self, Fill, Length, Ratio},
        Layout, Rect,
    },
    style::{Color, Style},
    symbols::scrollbar,
    text::Line,
    widgets::{
        Block, Borders, List, ListItem, Paragraph, Scrollbar, ScrollbarOrientation, ScrollbarState,
    },
};

use crate::ui::{
    App, CommitItem, Mode,
    forms::{DateForm, MessageField, MessageForm, SingleCommitForm, SingleField, TextInput},
    types::PaneFocus,
};

pub fn render_frame(app: &mut App, frame: &mut Frame) {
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

    let [graph_area, graph_info_area, control_area, footer_area] = vertical.areas(frame.area());

    match &app.mode {
        Mode::ViewCommits => {
            render_commit_list(app, frame, graph_area);
            render_selection_count(frame, graph_info_area, app.count_selected_commits());
        }
        Mode::EditMultipleMessage { .. } | Mode::EditMultipleDate { .. } => {
            render_commit_list(app, frame, graph_area);
            render_control_area(app, frame, control_area);
        }
        Mode::EditSingleCommit(form) => {
            render_edit_single_commit_area(form, frame, graph_area);
        }
    }
    render_footer_area(app, frame, footer_area);
}

fn render_commit_list(app: &mut App, frame: &mut Frame, area: Rect) {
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
                date_message_line(Some(commit.date), &commit.message)
            )
        })
        .collect();
    let content_width = before_lines
        .iter()
        .map(|text| text.chars().count())
        .max()
        .unwrap_or(0);
    app.list_column = app.list_column.min(content_width.saturating_sub(width));

    let list_focused = after_area.is_none() || app.mode.focused_pane() == Some(PaneFocus::List);
    let viewport = ListViewport {
        column: app.list_column,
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
            .position(app.list_column);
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
    let regex = if matches!(app.mode, Mode::EditMultipleMessage { .. }) {
        app.message_form.compile_regex().ok().flatten()
    } else {
        None
    };
    let items: Vec<_> = rows
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let commit = &item.commit;
            let mut date = Some(commit.date);
            let mut message = Cow::Borrowed(commit.message.as_str());
            if item.selected {
                if let Mode::EditMultipleDate { form, .. } = &app.mode {
                    date = form
                        .adjusted_dates(commit)
                        .ok()
                        .map(|dates| dates.committer);
                } else if let Some(regex) = &regex {
                    message = app.message_form.replace(regex, &commit.message);
                }
            }

            let changed = date != Some(commit.date) || message != commit.message;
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

fn render_selection_count(frame: &mut Frame, area: Rect, selected_count: usize) {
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

fn render_control_area(app: &App, frame: &mut Frame, area: Rect) {
    let focused = app.mode.focused_pane() == Some(PaneFocus::Form);
    let border_block = Block::new()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(if focused { Color::Yellow } else { Color::White }));
    let inner_area = border_block.inner(area);
    frame.render_widget(border_block, area);

    match &app.mode {
        Mode::EditMultipleMessage { .. } => {
            render_edit_multiple_message_control(&app.message_form, focused, frame, inner_area);
        }
        Mode::EditMultipleDate { form, .. } => {
            render_edit_multiple_date_control(form, focused, frame, inner_area);
        }
        _ => {}
    }
}

fn render_edit_multiple_message_control(
    form: &MessageForm,
    focused: bool,
    frame: &mut Frame,
    area: Rect,
) {
    let vertical = Layout::vertical([Length(3), Constraint::Min(3)]);
    let [checkboxes_area, input_area] = vertical.areas(area);
    let horizontal = Layout::horizontal([
        Fill(1),
        Length(12),
        Length(5),
        Length(20),
        Length(5),
        Length(15),
        Length(5),
        Fill(1),
    ]);
    let [
        _,
        regex_label,
        regex_box,
        all_label,
        all_box,
        case_label,
        case_box,
        _,
    ] = horizontal.areas(checkboxes_area);
    let checkboxes = [
        (
            MessageField::UseRegex,
            "Use Regex ",
            form.use_regex,
            regex_label,
            regex_box,
        ),
        (
            MessageField::SearchAll,
            "Search All Matches ",
            form.search_all,
            all_label,
            all_box,
        ),
        (
            MessageField::CaseSensitive,
            "Case Sensitive ",
            form.case_sensitive,
            case_label,
            case_box,
        ),
    ];

    for (field, label, checked, label_area, box_area) in checkboxes {
        let style = focus_style(focused && form.focus == field);
        let label = Paragraph::new(label)
            .alignment(Alignment::Right)
            .style(style);
        let checkbox = Paragraph::new(if checked { "[x]" } else { "[ ]" })
            .alignment(Alignment::Left)
            .style(style);
        frame.render_widget(label, label_area);
        frame.render_widget(checkbox, box_area);
    }

    let [before, after] = Layout::horizontal([Ratio(1, 2); 2]).areas(input_area);
    render_text_input(
        frame,
        before,
        " Filter by ",
        &form.before,
        focused && form.focus == MessageField::Before,
    );
    render_text_input(
        frame,
        after,
        " Replaced By ",
        &form.after,
        focused && form.focus == MessageField::After,
    );
}

fn render_edit_multiple_date_control(
    form: &DateForm,
    focused: bool,
    frame: &mut Frame,
    area: Rect,
) {
    let [title_area, _, input_row] =
        Layout::vertical([Length(1), Length(1), Length(3)]).areas(area);
    let title =
        Paragraph::new("Adjust Date/Time for Selected Commits").alignment(Alignment::Center);
    frame.render_widget(title, title_area);

    let field_areas: [Rect; 8] = Layout::horizontal([
        Fill(1),
        Length(12),
        Length(12),
        Length(12),
        Length(12),
        Length(12),
        Length(12),
        Fill(1),
    ])
    .areas(input_row);
    for ((label, value, field_focused), &area) in form.fields().zip(&field_areas[1..7]) {
        let widget = Paragraph::new(format!("{value:+}"))
            .alignment(Alignment::Center)
            .block(
                Block::new()
                    .borders(Borders::ALL)
                    .title(label)
                    .title_alignment(Alignment::Center)
                    .border_style(focus_style(focused && field_focused)),
            );
        frame.render_widget(widget, area);
    }
}

fn render_footer_area(app: &App, frame: &mut Frame, area: Rect) {
    let mode_name = app.mode.display_name();
    let footer_text = format!("{mode_name} Mode | Ctrl+h to show keys");

    frame.render_widget(Line::from(footer_text).centered(), area);
}

fn render_edit_single_commit_area(form: &SingleCommitForm, frame: &mut Frame, area: Rect) {
    let commit = &form.commit;
    let vertical = Layout::vertical([Length(3), Length(3), Length(3), Fill(1)]);
    let [info_area, message_area, date_time_area, _] = vertical.areas(area);
    let commit_info = format!(
        "Editing Commit: ({}) {}",
        &commit.id.to_string()[..8],
        commit.date.format("%b %d %Y %H:%M:%S"),
    );
    let info_paragraph = Paragraph::new(vec![Line::from(""), Line::from(commit_info).centered()])
        .block(Block::new().borders(Borders::NONE));
    frame.render_widget(info_paragraph, info_area);

    let [date_area, time_area] = Layout::horizontal([Ratio(1, 2); 2]).areas(date_time_area);
    render_text_input(
        frame,
        message_area,
        " Commit Message ",
        &form.message,
        form.focus == SingleField::Message,
    );
    render_text_input(
        frame,
        date_area,
        " Date (YYYY-MM-DD) ",
        &form.date,
        form.focus == SingleField::Date,
    );
    render_text_input(
        frame,
        time_area,
        " Time (HH:MM:SS) ",
        &form.time,
        form.focus == SingleField::Time,
    );
}

fn render_text_input(frame: &mut Frame, area: Rect, title: &str, input: &TextInput, focused: bool) {
    let widget = Paragraph::new(input.display(focused)).block(
        Block::new()
            .borders(Borders::ALL)
            .title(title)
            .title_alignment(Alignment::Center)
            .border_style(focus_style(focused)),
    );
    frame.render_widget(widget, area);
}

fn focus_style(focused: bool) -> Style {
    if focused {
        Style::default().fg(Color::Yellow)
    } else {
        Style::default()
    }
}
