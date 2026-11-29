use ratatui::{
    Frame,
    layout::{
        Alignment,
        Constraint::{Fill, Length, Ratio},
        Layout, Rect,
    },
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Padding, Paragraph},
};

use super::text;
use crate::ui::forms::{
    DateForm, MessageField, MessageForm, SingleCommitForm, SingleField, TextInput,
};

pub(super) const MESSAGE_HEIGHT: u16 = 6;
pub(super) const DATE_HEIGHT: u16 = 5;

pub(super) fn render_message(
    form: &MessageForm,
    focused: bool,
    invalid: bool,
    frame: &mut Frame,
    area: Rect,
) {
    let panel = form_panel(focused).padding(Padding::horizontal(1));
    let inside = panel.inner(area);
    frame.render_widget(panel, area);
    let [options, inputs] = Layout::vertical([Length(1), Length(3)]).areas(inside);
    let labels = if options.width >= 59 {
        ["Use Regex", "Search All Matches", "Case Sensitive"]
    } else {
        ["Regex", "All", "Case"]
    };
    let fields = [
        (MessageField::UseRegex, form.use_regex),
        (MessageField::SearchAll, form.search_all),
        (MessageField::CaseSensitive, form.case_sensitive),
    ];
    let mut checkboxes = Vec::new();
    for ((field, checked), label) in fields.into_iter().zip(labels) {
        if !checkboxes.is_empty() {
            checkboxes.push(Span::raw("  "));
        }
        let mark = if checked { 'x' } else { ' ' };
        checkboxes.push(Span::styled(
            format!("{label} [{mark}]"),
            focus_style(focused && form.focus == field),
        ));
    }
    frame.render_widget(Line::from(checkboxes).centered(), options);

    let [before, after] = Layout::horizontal([Ratio(1, 2); 2])
        .spacing(1)
        .areas(inputs);
    let filter_title = if invalid { "Filter by !" } else { "Filter by" };
    render_input(
        frame,
        before,
        filter_title,
        &form.before,
        focused && form.focus == MessageField::Before,
    );
    render_input(
        frame,
        after,
        "Replaced By",
        &form.after,
        focused && form.focus == MessageField::After,
    );
}

pub(super) fn render_date(form: &DateForm, focused: bool, frame: &mut Frame, area: Rect) {
    let title = if area.width >= 42 {
        " Adjust Date/Time for Selected Commits "
    } else {
        " Adjust Date/Time "
    };
    let panel = form_panel(focused).title(title);
    let inside = panel.inner(area);
    frame.render_widget(panel, area);
    let fields: [Rect; 6] = Layout::horizontal([Fill(1); 6])
        .spacing(u16::from(inside.width >= 62))
        .areas(inside);
    for (((label, value, active), compact), area) in form
        .fields()
        .zip(["Yr", "Mo", "Day", "Hr", "Min", "Sec"])
        .zip(fields)
    {
        let label = if usize::from(area.width.saturating_sub(2)) >= label.len() {
            label
        } else {
            compact
        };
        let field = input_block(label, focused && active, area.width);
        frame.render_widget(
            Paragraph::new(format!("{value:+}")).centered().block(field),
            area,
        );
    }
}

pub(super) fn render_single(form: &SingleCommitForm, frame: &mut Frame, area: Rect) {
    let message_height = u16::try_from(form.message.as_str().split('\n').count())
        .unwrap_or(u16::MAX)
        .saturating_add(2)
        .min(area.height.saturating_sub(4));
    let [header, message, datetime, _] =
        Layout::vertical([Length(1), Length(message_height), Length(3), Fill(1)]).areas(area);

    let id = form.commit.id.to_string();
    let commit_label = format!("Editing Commit: ({})", &id[..8]);
    let header_text = format!(
        "{commit_label} {} UTC",
        form.commit.committer_date.format("%b %d %Y %H:%M:%S")
    );
    let header_text = if text::width(&header_text) <= usize::from(header.width) {
        header_text
    } else {
        format!("{commit_label} · UTC")
    };
    frame.render_widget(Line::from(header_text).centered(), header);

    let message_label = if form.commit.message.is_some() {
        "Commit Message"
    } else {
        "Commit Message (replace non-UTF-8)"
    };
    render_input(
        frame,
        message,
        message_label,
        &form.message,
        form.focus == SingleField::Message,
    );

    let [date, time] = Layout::horizontal([Ratio(1, 2); 2])
        .spacing(1)
        .areas(datetime);
    let date_title = if date.width >= 22 {
        "Date (YYYY-MM-DD)"
    } else {
        "Date"
    };
    let time_title = if time.width >= 20 {
        "Time (HH:MM:SS)"
    } else {
        "Time"
    };
    render_input(
        frame,
        date,
        date_title,
        &form.date,
        form.focus == SingleField::Date,
    );
    render_input(
        frame,
        time,
        time_title,
        &form.time,
        form.focus == SingleField::Time,
    );
}

fn render_input(frame: &mut Frame, area: Rect, label: &str, input: &TextInput, focused: bool) {
    let block = input_block(label, focused, area.width).padding(Padding::horizontal(1));
    let inside = block.inner(area);
    frame.render_widget(block, area);
    frame.render_widget(Paragraph::new(input_lines(input, focused, inside)), inside);
}

fn form_panel(focused: bool) -> Block<'static> {
    Block::new()
        .borders(Borders::ALL)
        .title_alignment(Alignment::Center)
        .border_style(Style::default().fg(if focused { Color::Yellow } else { Color::White }))
}

fn input_block(label: &str, focused: bool, width: u16) -> Block<'static> {
    let title = if label.len() + 2 <= usize::from(width.saturating_sub(2)) {
        format!(" {label} ")
    } else {
        label.to_owned()
    };
    Block::new()
        .borders(Borders::ALL)
        .title(title)
        .title_alignment(Alignment::Center)
        .border_style(focus_style(focused))
}

fn input_lines(input: &TextInput, focused: bool, area: Rect) -> Vec<Line<'static>> {
    let width = usize::from(area.width);
    let height = usize::from(area.height);
    if width == 0 || height == 0 {
        return Vec::new();
    }
    let before = &input.as_str()[..input.cursor_byte_index()];
    let cursor_row = before.bytes().filter(|&byte| byte == b'\n').count();
    let cursor_prefix = before.rsplit('\n').next().unwrap_or_default();
    let cursor_column = text::width(&text::display(cursor_prefix));
    let first_row = if focused {
        cursor_row.saturating_sub(height - 1)
    } else {
        0
    };

    input
        .as_str()
        .split('\n')
        .enumerate()
        .skip(first_row)
        .take(height)
        .map(|(index, line)| {
            if focused && index == cursor_row {
                let (before, after) = line.split_at(cursor_prefix.len());
                let start = (cursor_column + 1).saturating_sub(width);
                let mut content =
                    text::window(&text::display(before), start, cursor_column - start);
                content.push('│');
                content.push_str(&text::window(
                    &text::display(after),
                    0,
                    width - (cursor_column - start) - 1,
                ));
                Line::from(content)
            } else {
                Line::from(text::window(&text::display(line), 0, width))
            }
        })
        .collect()
}

fn focus_style(focused: bool) -> Style {
    if focused {
        Style::default().fg(Color::Yellow)
    } else {
        Style::default()
    }
}
