use ratatui::{
    Frame,
    layout::{
        Constraint::{Fill, Length, Ratio},
        Layout, Rect,
    },
    style::{Color, Style},
    text::Line,
    widgets::{Block, Borders, Paragraph},
};

use super::text;
use crate::ui::forms::{
    DateForm, MessageField, MessageForm, SingleCommitForm, SingleField, TextInput,
};

pub(super) fn render_message(
    form: &MessageForm,
    focused: bool,
    invalid: bool,
    frame: &mut Frame,
    area: Rect,
) {
    let [options, find, replace] = Layout::vertical([Length(1); 3]).areas(area);
    let wide = area.width >= 56;
    let labels = if wide {
        ["Regex", "All matches", "Match case"]
    } else {
        ["Regex", "All", "Case"]
    };
    let fields = [
        (MessageField::UseRegex, form.use_regex),
        (MessageField::SearchAll, form.search_all),
        (MessageField::CaseSensitive, form.case_sensitive),
    ];
    let option_areas: [Rect; 3] = if wide {
        Layout::horizontal([Length(13), Length(19), Fill(1)]).areas(options)
    } else {
        Layout::horizontal([Fill(1); 3]).areas(options)
    };
    for (((field, checked), label), area) in fields.into_iter().zip(labels).zip(option_areas) {
        let focused = focused && form.focus == field;
        let mark = if checked { 'x' } else { ' ' };
        frame.render_widget(
            Line::styled(
                format!("{}[{mark}] {label}", pointer(focused)),
                focus_style(focused),
            ),
            area,
        );
    }

    let label = if invalid { "Find!  " } else { "Find   " };
    render_field(
        label,
        &form.before,
        focused && form.focus == MessageField::Before,
        frame,
        find,
    );
    render_field(
        "Replace",
        &form.after,
        focused && form.focus == MessageField::After,
        frame,
        replace,
    );
}

pub(super) fn date_height(width: u16) -> u16 {
    if width >= 72 { 1 } else { 2 }
}

pub(super) fn render_date(form: &DateForm, focused: bool, frame: &mut Frame, area: Rect) {
    let wide = date_height(area.width) == 1;
    let fields: [Rect; 6] = if wide {
        Layout::horizontal([Fill(1); 6]).areas(area)
    } else {
        let [first, second] = Layout::vertical([Length(1); 2]).areas(area);
        let [year, month, day] = Layout::horizontal([Fill(1); 3]).areas(first);
        let [hour, minute, second] = Layout::horizontal([Fill(1); 3]).areas(second);
        [year, month, day, hour, minute, second]
    };
    for (((label, value, active), short), area) in form
        .fields()
        .zip(["Year", "Month", "Day", "Hour", "Min", "Sec"])
        .zip(fields)
    {
        let label = if wide { label } else { short };
        let focused = focused && active;
        frame.render_widget(
            Line::styled(
                format!("{}{label} {value:+}", pointer(focused)),
                focus_style(focused),
            ),
            area,
        );
    }
}

pub(super) fn render_single(form: &SingleCommitForm, frame: &mut Frame, area: Rect) {
    let [header, message, datetime] = Layout::vertical([Length(1), Fill(1), Length(1)]).areas(area);
    let id = form.commit.id.to_string();
    frame.render_widget(
        Line::from(format!("Editing commit {} · UTC", &id[..8])),
        header,
    );

    let focused = form.focus == SingleField::Message;
    let label = if form.commit.message.is_some() {
        "Message"
    } else {
        "Message (replace non-UTF-8)"
    };
    let block = Block::new()
        .borders(Borders::ALL)
        .title(format!(" {}{label} ", pointer(focused)))
        .border_style(focus_style(focused));
    let message_area = block.inner(message);
    frame.render_widget(block, message);
    frame.render_widget(
        Paragraph::new(input_lines(&form.message, focused, message_area)),
        message_area,
    );

    let [date, time] = Layout::horizontal([Ratio(1, 2); 2]).areas(datetime);
    render_field(
        "Date",
        &form.date,
        form.focus == SingleField::Date,
        frame,
        date,
    );
    render_field(
        "Time",
        &form.time,
        form.focus == SingleField::Time,
        frame,
        time,
    );
}

fn render_field(label: &str, input: &TextInput, focused: bool, frame: &mut Frame, area: Rect) {
    let label = format!("{}{label} ", pointer(focused));
    let width = u16::try_from(text::width(&label))
        .unwrap_or(u16::MAX)
        .min(area.width);
    let [label_area, value_area] = Layout::horizontal([Length(width), Fill(1)]).areas(area);
    frame.render_widget(Line::styled(label, focus_style(focused)), label_area);
    frame.render_widget(
        Paragraph::new(input_lines(input, focused, value_area)),
        value_area,
    );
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
                content.push('▏');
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

fn pointer(focused: bool) -> char {
    if focused { '>' } else { ' ' }
}

fn focus_style(focused: bool) -> Style {
    if focused {
        Style::default().fg(Color::Yellow)
    } else {
        Style::default()
    }
}
