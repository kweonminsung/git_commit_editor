use std::borrow::Cow;

use ratatui::{
    Frame,
    layout::{
        Alignment,
        Constraint::{self, Fill, Length, Ratio},
        Layout, Rect,
    },
    style::{Color, Style},
    text::Line,
    widgets::{Block, Borders, Paragraph},
};

use crate::ui::{
    App, Mode,
    forms::{DateForm, MessageField, MessageForm, SingleCommitForm, SingleField, TextInput},
    types::PaneFocus,
};

pub(super) fn render_batch(app: &App, frame: &mut Frame, area: Rect) {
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

pub(super) fn render_single(form: &SingleCommitForm, frame: &mut Frame, area: Rect) {
    let commit = &form.commit;
    let vertical = Layout::vertical([Length(3), Length(3), Length(3), Fill(1)]);
    let [info_area, message_area, date_time_area, _] = vertical.areas(area);
    let commit_info = format!(
        "Editing Commit: ({}) {}",
        &commit.id.to_string()[..8],
        commit.committer_date.format("%b %d %Y %H:%M:%S"),
    );
    let info_paragraph = Paragraph::new(vec![Line::from(""), Line::from(commit_info).centered()])
        .block(Block::new().borders(Borders::NONE));
    frame.render_widget(info_paragraph, info_area);

    let [date_area, time_area] = Layout::horizontal([Ratio(1, 2); 2]).areas(date_time_area);
    render_text_input(
        frame,
        message_area,
        if commit.message.is_some() {
            " Commit Message "
        } else {
            " Commit Message (replace non-UTF-8) "
        },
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
    let text = if focused {
        let mut text = input.as_str().to_string();
        text.insert(input.cursor_byte_index(), '│');
        Cow::Owned(text)
    } else {
        Cow::Borrowed(input.as_str())
    };
    let widget = Paragraph::new(text).block(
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
