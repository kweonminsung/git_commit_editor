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

use super::super::forms::{
    DateForm, MessageField, MessageForm, SingleCommitForm, SingleField, TextInput,
};
use super::text;

pub(super) const MESSAGE_HEIGHT: u16 = 6;
pub(super) const DATE_HEIGHT: u16 = 5;

pub(super) fn render_message(
    frame: &mut Frame,
    area: Rect,
    form: &MessageForm,
    focused: bool,
    invalid_pattern: bool,
) {
    let panel = form_panel(focused).padding(Padding::horizontal(1));
    let content_area = panel.inner(area);
    frame.render_widget(panel, area);
    let [options, inputs] = Layout::vertical([Length(1), Length(3)]).areas(content_area);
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
    let filter_title = if invalid_pattern {
        "Filter by !"
    } else {
        "Filter by"
    };
    render_input(
        frame,
        before,
        &form.before,
        filter_title,
        focused && form.focus == MessageField::Before,
    );
    render_input(
        frame,
        after,
        &form.after,
        "Replaced By",
        focused && form.focus == MessageField::After,
    );
}

pub(super) fn render_date(frame: &mut Frame, area: Rect, form: &DateForm, focused: bool) {
    let title = if area.width >= 42 {
        " Adjust Date/Time for Selected Commits "
    } else {
        " Adjust Date/Time "
    };
    let panel = form_panel(focused).title(title);
    let content_area = panel.inner(area);
    frame.render_widget(panel, area);
    let field_areas: [Rect; 6] = Layout::horizontal([Fill(1); 6])
        .spacing(u16::from(content_area.width >= 62))
        .areas(content_area);
    for (((label, value, field_focused), short_label), field_area) in form
        .fields()
        .zip(["Yr", "Mo", "Day", "Hr", "Min", "Sec"])
        .zip(field_areas)
    {
        let label = if usize::from(field_area.width.saturating_sub(2)) >= label.len() {
            label
        } else {
            short_label
        };
        let field = input_block(label, focused && field_focused, field_area.width);
        frame.render_widget(
            Paragraph::new(format!("{value:+}")).centered().block(field),
            field_area,
        );
    }
}

pub(super) fn render_single(frame: &mut Frame, area: Rect, form: &SingleCommitForm) {
    let message_height = u16::try_from(form.message.as_str().split('\n').count())
        .unwrap_or(u16::MAX)
        .saturating_add(2)
        .min(area.height.saturating_sub(4));
    let [header_area, message_area, datetime_area, _] =
        Layout::vertical([Length(1), Length(message_height), Length(3), Fill(1)]).areas(area);

    let id = form.commit.id.to_string();
    let commit_label = format!("Editing Commit: ({})", &id[..8]);
    let header_text = format!(
        "{commit_label} {} UTC",
        form.commit.committer_date.format("%b %d %Y %H:%M:%S")
    );
    let header_text = if text::width(&header_text) <= usize::from(header_area.width) {
        header_text
    } else {
        format!("{commit_label} · UTC")
    };
    frame.render_widget(Line::from(header_text).centered(), header_area);

    let message_label = if form.commit.message.is_some() {
        "Commit Message"
    } else {
        "Commit Message (replace non-UTF-8)"
    };
    render_input(
        frame,
        message_area,
        &form.message,
        message_label,
        form.focus == SingleField::Message,
    );

    let [date_area, time_area] = Layout::horizontal([Ratio(1, 2); 2])
        .spacing(1)
        .areas(datetime_area);
    let date_title = if date_area.width >= 22 {
        "Date (YYYY-MM-DD)"
    } else {
        "Date"
    };
    let time_title = if time_area.width >= 20 {
        "Time (HH:MM:SS)"
    } else {
        "Time"
    };
    render_input(
        frame,
        date_area,
        &form.date,
        date_title,
        form.focus == SingleField::Date,
    );
    render_input(
        frame,
        time_area,
        &form.time,
        time_title,
        form.focus == SingleField::Time,
    );
}

fn render_input(frame: &mut Frame, area: Rect, input: &TextInput, label: &str, focused: bool) {
    let block = input_block(label, focused, area.width).padding(Padding::horizontal(1));
    let content_area = block.inner(area);
    frame.render_widget(block, area);
    frame.render_widget(
        Paragraph::new(input_lines(content_area, input, focused)),
        content_area,
    );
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

fn input_lines(area: Rect, input: &TextInput, focused: bool) -> Vec<Line<'static>> {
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
