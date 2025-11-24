use chrono::Datelike;
use ratatui::{
    Frame,
    layout::{
        Alignment,
        Constraint::{self, Fill, Length, Ratio},
        Flex, Layout, Rect,
    },
    style::{Color, Style},
    symbols::scrollbar,
    text::Line,
    widgets::{Block, Borders, Clear, List, ListItem, Paragraph, Scrollbar, ScrollbarOrientation},
};

use crate::ui::types::{
    FocusedArea, FocusedEditDateArea, FocusedEditMessageArea, FocusedEditSingleCommitArea,
};

use super::{App, Mode};

/// Convert character index to byte index for UTF-8 strings
fn char_to_byte_index(s: &str, char_idx: usize) -> usize {
    s.char_indices()
        .nth(char_idx)
        .map(|(byte_idx, _)| byte_idx)
        .unwrap_or(s.len())
}

pub fn draw(app: &mut App, frame: &mut Frame) {
    let selected_commit_cnt = app.count_selected_commits();

    let vertical = Layout::vertical([
        Fill(1),
        if app.mode == Mode::ViewCommits {
            Length(1)
        } else {
            Length(0)
        },
        match app.mode {
            Mode::EditMultipleMessage => Length(7),
            Mode::EditMutipleDate => Length(7),
            Mode::EditSingleCommit | Mode::ViewCommits => Length(0),
        },
        Length(1),
    ]);

    let [graph_area, graph_info_area, control_area, footer_area] = vertical.areas(frame.area());

    match app.mode {
        Mode::ViewCommits => {
            render_graph_area(app, frame, graph_area);
            render_graph_info_area(frame, graph_info_area, selected_commit_cnt);
        }
        Mode::EditMultipleMessage | Mode::EditMutipleDate => {
            render_graph_with_diff(app, frame, graph_area);
            render_control_area(app, frame, control_area);
        }
        Mode::EditSingleCommit => {
            render_edit_single_commit_area(app, frame, graph_area);
        }
    }
    render_footer_area(app, frame, footer_area);

    // Edit mode select popup
    if app.show_edit_mode_select_popup {
        render_edit_mode_select_popup(app, frame, selected_commit_cnt);
    }

    // Alert popup
    if app.show_alert_popup {
        render_alert_popup(app, frame);
    }

    // Confirm popup
    if app.show_confirm_popup {
        render_confirm_popup(app, frame);
    }

    // Help popup
    if app.show_help_popup {
        render_help_popup(app, frame);
    }
}

fn render_graph_area(app: &mut App, frame: &mut Frame, area: Rect) {
    let visible_cnt = area.height.saturating_sub(2) as usize;
    let start = app
        .graph_area_vertical_scroll
        .min(app.commit_items_cnt.saturating_sub(visible_cnt));
    let end = (start + visible_cnt).min(app.commit_items_cnt);
    let visible_commits = &app.commit_items[start..end];

    // Calculate max content width
    let max_content_width = visible_commits
        .iter()
        .map(|item| {
            let text = format!(
                " ({}) {} | {}",
                item.commit.id.chars().take(8).collect::<String>(),
                item.commit.date.format("%b %d %Y %H:%M:%S"),
                item.commit.message
            );
            text.chars().count()
        })
        .max()
        .unwrap_or(0);

    let viewport_width = area.width.saturating_sub(4) as usize; // Subtract borders
    let max_horizontal_scroll = max_content_width.saturating_sub(viewport_width);

    // Clamp horizontal scroll
    app.graph_area_horizontal_scroll = app.graph_area_horizontal_scroll.min(max_horizontal_scroll);

    let items: Vec<ListItem> = visible_commits
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let index = start + i;
            let full_text = format!(
                " ({}) {} | {}",
                item.commit.id.chars().take(8).collect::<String>(),
                item.commit.date.format("%b %d %Y %H:%M:%S"),
                item.commit.message
            );

            // Apply horizontal scroll offset
            let text: String = full_text
                .chars()
                .skip(app.graph_area_horizontal_scroll)
                .take(viewport_width)
                .collect();

            if index == app.graph_area_vertical_scroll {
                ListItem::new(
                    Line::from(text).style(Style::default().bg(Color::Yellow).fg(Color::Black)),
                )
            } else if item.selected {
                ListItem::new(
                    Line::from(text).style(Style::default().bg(Color::Blue).fg(Color::White)),
                )
            } else {
                ListItem::new(
                    Line::from(text).style(Style::default().bg(Color::Reset).fg(Color::Reset)),
                )
            }
        })
        .collect();

    let list = List::new(items).block(
        Block::new()
            .borders(Borders::ALL)
            .title(" Commits ")
            .title_alignment(Alignment::Center),
    );

    app.graph_area_vertical_scroll_state = app
        .graph_area_vertical_scroll_state
        .content_length(app.commit_items_cnt)
        .viewport_content_length(visible_cnt)
        .position(app.graph_area_vertical_scroll);

    app.graph_area_horizontal_scroll_state = app
        .graph_area_horizontal_scroll_state
        .content_length(max_content_width)
        .viewport_content_length(viewport_width)
        .position(app.graph_area_horizontal_scroll);

    frame.render_widget(list, area);
    frame.render_stateful_widget(
        Scrollbar::new(ScrollbarOrientation::VerticalRight)
            .symbols(scrollbar::VERTICAL)
            .begin_symbol(None)
            .track_symbol(None)
            .end_symbol(None),
        area,
        &mut app.graph_area_vertical_scroll_state,
    );

    // Render horizontal scrollbar if content is wider than viewport
    if max_content_width > viewport_width {
        frame.render_stateful_widget(
            Scrollbar::new(ScrollbarOrientation::HorizontalBottom)
                .symbols(scrollbar::HORIZONTAL)
                .begin_symbol(None)
                .track_symbol(None)
                .end_symbol(None),
            area,
            &mut app.graph_area_horizontal_scroll_state,
        );
    }
}

fn render_graph_with_diff(app: &mut App, frame: &mut Frame, area: Rect) {
    let visible_cnt = area.height.saturating_sub(2) as usize;
    let start = app
        .graph_area_vertical_scroll
        .min(app.commit_items_cnt.saturating_sub(visible_cnt));
    let end = (start + visible_cnt).min(app.commit_items_cnt);
    let visible_commits = &app.commit_items[start..end];

    // Calculate max content width for both before and after
    let max_content_width_before = visible_commits
        .iter()
        .map(|item| {
            let text = format!(
                " ({}) {} | {}",
                item.commit.id.chars().take(8).collect::<String>(),
                item.commit.date.format("%b %d %Y %H:%M:%S"),
                item.commit.message
            );
            text.chars().count()
        })
        .max()
        .unwrap_or(0);

    let viewport_width = (area.width / 2).saturating_sub(4) as usize; // Half width minus borders
    let max_horizontal_scroll = max_content_width_before.saturating_sub(viewport_width);

    // Clamp horizontal scroll
    app.graph_area_horizontal_scroll = app.graph_area_horizontal_scroll.min(max_horizontal_scroll);

    let items: Vec<ListItem> = visible_commits
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let index = start + i;
            let full_text = format!(
                " ({}) {} | {}",
                item.commit.id.chars().take(8).collect::<String>(),
                item.commit.date.format("%b %d %Y %H:%M:%S"),
                item.commit.message
            );

            // Apply horizontal scroll offset
            let text: String = full_text
                .chars()
                .skip(app.graph_area_horizontal_scroll)
                .take(viewport_width)
                .collect();

            if app.focused_area == FocusedArea::GraphArea && index == app.graph_area_vertical_scroll
            {
                ListItem::new(
                    Line::from(text).style(Style::default().bg(Color::Yellow).fg(Color::Black)),
                )
            } else if item.selected {
                ListItem::new(
                    Line::from(text).style(Style::default().bg(Color::Blue).fg(Color::White)),
                )
            } else {
                ListItem::new(
                    Line::from(text).style(Style::default().bg(Color::Reset).fg(Color::Reset)),
                )
            }
        })
        .collect();

    let list_origin = List::new(items.clone()).block(
        Block::new()
            .borders(Borders::ALL)
            .title(" Before ")
            .title_alignment(Alignment::Center)
            .border_style(
                Style::default().fg(if app.focused_area == FocusedArea::GraphArea {
                    Color::Yellow
                } else {
                    Color::White
                }),
            ),
    );

    // Apply filter to create changed items
    let changed_items: Vec<ListItem> = visible_commits
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let index = start + i;

            let (filtered_date, filtered_message, has_changes) = if item.selected {
                if app.mode == Mode::EditMutipleDate {
                    // Apply date adjustment
                    let adjusted_date = item.commit.date
                        + chrono::Duration::days(app.date_adjustment_day as i64)
                        + chrono::Duration::hours(app.date_adjustment_hour as i64)
                        + chrono::Duration::minutes(app.date_adjustment_minute as i64)
                        + chrono::Duration::seconds(app.date_adjustment_second as i64);

                    // Apply year and month adjustments separately
                    let adjusted_date =
                        if app.date_adjustment_year != 0 || app.date_adjustment_month != 0 {
                            let year = adjusted_date.year() + app.date_adjustment_year;
                            let month = adjusted_date.month() as i32 + app.date_adjustment_month;

                            let (final_year, final_month) = if month <= 0 {
                                (year + (month - 12) / 12, ((month - 1) % 12 + 12) % 12 + 1)
                            } else if month > 12 {
                                (year + (month - 1) / 12, ((month - 1) % 12) + 1)
                            } else {
                                (year, month)
                            };

                            adjusted_date
                                .with_year(final_year)
                                .and_then(|d| d.with_month(final_month as u32))
                                .unwrap_or(adjusted_date)
                        } else {
                            adjusted_date
                        };

                    let date_changed = adjusted_date != item.commit.date;
                    (adjusted_date, item.commit.message.clone(), date_changed)
                } else {
                    // Apply message filter for EditMultipleMessage mode
                    let filtered_msg = app.apply_message_filter(&item.commit.message);
                    let message_changed = filtered_msg != item.commit.message;
                    (item.commit.date, filtered_msg, message_changed)
                }
            } else {
                (item.commit.date, item.commit.message.clone(), false)
            };

            let full_text = format!(
                " {} | {}",
                filtered_date.format("%b %d %Y %H:%M:%S"),
                filtered_message
            );

            // Apply horizontal scroll offset
            let text: String = full_text
                .chars()
                .skip(app.graph_area_horizontal_scroll)
                .take(viewport_width)
                .collect();

            if app.focused_area == FocusedArea::GraphArea && index == app.graph_area_vertical_scroll
            {
                ListItem::new(
                    Line::from(text).style(Style::default().bg(Color::Yellow).fg(Color::Black)),
                )
            } else if has_changes {
                ListItem::new(
                    Line::from(text).style(Style::default().bg(Color::Green).fg(Color::Black)),
                )
            } else if item.selected {
                ListItem::new(
                    Line::from(text).style(Style::default().bg(Color::Blue).fg(Color::White)),
                )
            } else {
                ListItem::new(
                    Line::from(text).style(Style::default().bg(Color::Reset).fg(Color::Reset)),
                )
            }
        })
        .collect();

    let list_result = List::new(changed_items).block(
        Block::new()
            .borders(Borders::ALL)
            .title(" After ")
            .title_alignment(Alignment::Center)
            .border_style(Style::default().fg(Color::Green).bg(Color::Reset)),
    );

    let horizontal = Layout::horizontal([Ratio(1, 2); 2]);
    let [origin_area, result_area] = horizontal.areas(area);

    app.graph_area_vertical_scroll_state = app
        .graph_area_vertical_scroll_state
        .content_length(app.commit_items_cnt)
        .viewport_content_length(visible_cnt)
        .position(app.graph_area_vertical_scroll);

    app.graph_area_horizontal_scroll_state = app
        .graph_area_horizontal_scroll_state
        .content_length(max_content_width_before)
        .viewport_content_length(viewport_width)
        .position(app.graph_area_horizontal_scroll);

    // Render original graph area
    frame.render_widget(list_origin, origin_area);
    frame.render_stateful_widget(
        Scrollbar::new(ScrollbarOrientation::VerticalRight)
            .symbols(scrollbar::VERTICAL)
            .begin_symbol(None)
            .track_symbol(None)
            .end_symbol(None),
        origin_area,
        &mut app.graph_area_vertical_scroll_state,
    );

    // Render horizontal scrollbar for before panel if content is wider than viewport
    if max_content_width_before > viewport_width {
        frame.render_stateful_widget(
            Scrollbar::new(ScrollbarOrientation::HorizontalBottom)
                .symbols(scrollbar::HORIZONTAL)
                .begin_symbol(None)
                .track_symbol(None)
                .end_symbol(None),
            origin_area,
            &mut app.graph_area_horizontal_scroll_state,
        );
    }

    // Render result graph area
    frame.render_widget(list_result, result_area);
}

fn render_graph_info_area(frame: &mut Frame, area: Rect, selected_commit_cnt: usize) {
    frame.render_widget(
        Line::from(if selected_commit_cnt == 0 {
            "No commits selected.".to_string()
        } else {
            format!("{} commit(s) selected.", selected_commit_cnt)
        })
        .centered(),
        area,
    );
}

fn render_control_area(app: &App, frame: &mut Frame, area: Rect) {
    let border_block = Block::new()
        .borders(Borders::ALL)
        .border_style(
            Style::default().fg(if app.focused_area == FocusedArea::ControlArea {
                Color::Yellow
            } else {
                Color::White
            }),
        );

    let inner_area = border_block.inner(area);
    frame.render_widget(border_block, area);

    match app.mode {
        Mode::EditMultipleMessage => {
            let vertical = Layout::vertical([Constraint::Length(3), Constraint::Min(3)]);
            let [checkboxes_area, input_area] = vertical.areas(inner_area);

            // Render checkboxes area
            let horizontal = Layout::horizontal([
                Constraint::Fill(1),
                Constraint::Length(12),
                Constraint::Length(5),
                Constraint::Length(20),
                Constraint::Length(5),
                Constraint::Length(15),
                Constraint::Length(5),
                Constraint::Fill(1),
            ]);
            let [
                _,
                use_regex_label_area,
                use_regex_checkbox_area,
                search_all_matches_label_area,
                search_all_matches_checkbox_area,
                case_sensitive_label_area,
                case_sensitive_checkbox_area,
                _,
            ] = horizontal.areas(checkboxes_area);

            // Use Regex checkbox
            let use_regex_focused = app.focused_area == FocusedArea::ControlArea
                && app.focused_edit_message_area == FocusedEditMessageArea::UseRegexCheckbox;
            let use_regex_label = Paragraph::new(Line::from("Use Regex "))
                .alignment(Alignment::Right)
                .style(if use_regex_focused {
                    Style::default().fg(Color::Yellow)
                } else {
                    Style::default()
                });
            frame.render_widget(use_regex_label, use_regex_label_area);

            let use_regex_checkbox_text = if app.use_regex_filter { "[x]" } else { "[ ]" };
            let use_regex_checkbox = Paragraph::new(Line::from(use_regex_checkbox_text))
                .alignment(Alignment::Left)
                .style(if use_regex_focused {
                    Style::default().fg(Color::Yellow)
                } else {
                    Style::default()
                });
            frame.render_widget(use_regex_checkbox, use_regex_checkbox_area);

            // Search All Matches checkbox
            let search_all_matches_focused = app.focused_area == FocusedArea::ControlArea
                && app.focused_edit_message_area
                    == FocusedEditMessageArea::SearchAllMatchesCheckbox;
            let search_all_matches_label = Paragraph::new(Line::from("Search All Matches "))
                .alignment(Alignment::Right)
                .style(if search_all_matches_focused {
                    Style::default().fg(Color::Yellow)
                } else {
                    Style::default()
                });
            frame.render_widget(search_all_matches_label, search_all_matches_label_area);

            let search_all_matches_checkbox_text =
                if app.search_all_matches { "[x]" } else { "[ ]" };
            let search_all_matches_checkbox =
                Paragraph::new(Line::from(search_all_matches_checkbox_text))
                    .alignment(Alignment::Left)
                    .style(if search_all_matches_focused {
                        Style::default().fg(Color::Yellow)
                    } else {
                        Style::default()
                    });
            frame.render_widget(
                search_all_matches_checkbox,
                search_all_matches_checkbox_area,
            );

            // Case Sensitive checkbox
            let case_sensitive_focused = app.focused_area == FocusedArea::ControlArea
                && app.focused_edit_message_area == FocusedEditMessageArea::CaseSensitiveCheckbox;
            let case_sensitive_label = Paragraph::new(Line::from("Case Sensitive "))
                .alignment(Alignment::Right)
                .style(if case_sensitive_focused {
                    Style::default().fg(Color::Yellow)
                } else {
                    Style::default()
                });
            frame.render_widget(case_sensitive_label, case_sensitive_label_area);

            let case_sensitive_checkbox_text = if app.case_sensitive_filter {
                "[x]"
            } else {
                "[ ]"
            };
            let case_sensitive_checkbox = Paragraph::new(Line::from(case_sensitive_checkbox_text))
                .alignment(Alignment::Left)
                .style(if case_sensitive_focused {
                    Style::default().fg(Color::Yellow)
                } else {
                    Style::default()
                });
            frame.render_widget(case_sensitive_checkbox, case_sensitive_checkbox_area);

            // Render commit message input area
            let horizontal = Layout::horizontal([Ratio(1, 2); 2]);
            let [before_input_area, after_input_area] = horizontal.areas(input_area);

            let before_focused = app.focused_area == FocusedArea::ControlArea
                && app.focused_edit_message_area == FocusedEditMessageArea::BeforeInput;

            // Add cursor to before input
            let before_text_with_cursor = if before_focused {
                let mut text = app.commit_msg_before_input.clone();
                let byte_idx = char_to_byte_index(&text, app.before_input_cursor);
                text.insert(byte_idx, '│');
                text
            } else {
                app.commit_msg_before_input.clone()
            };

            let before_input = Paragraph::new(before_text_with_cursor.as_str()).block(
                Block::new()
                    .borders(Borders::ALL)
                    .title(" Filter by ")
                    .title_alignment(Alignment::Center)
                    .border_style(if before_focused {
                        Style::default().fg(Color::Yellow)
                    } else {
                        Style::default()
                    }),
            );
            frame.render_widget(before_input, before_input_area);

            let after_focused = app.focused_area == FocusedArea::ControlArea
                && app.focused_edit_message_area == FocusedEditMessageArea::AfterInput;

            // Add cursor to after input
            let after_text_with_cursor = if after_focused {
                let mut text = app.commit_msg_after_input.clone();
                let byte_idx = char_to_byte_index(&text, app.after_input_cursor);
                text.insert(byte_idx, '│');
                text
            } else {
                app.commit_msg_after_input.clone()
            };

            let after_input = Paragraph::new(after_text_with_cursor.as_str()).block(
                Block::new()
                    .borders(Borders::ALL)
                    .title(" Replaced By ")
                    .title_alignment(Alignment::Center)
                    .border_style(if after_focused {
                        Style::default().fg(Color::Yellow)
                    } else {
                        Style::default()
                    }),
            );
            frame.render_widget(after_input, after_input_area);
        }
        Mode::EditMutipleDate => {
            let vertical = Layout::vertical([
                Constraint::Length(1),
                Constraint::Length(1),
                Constraint::Length(3),
            ]);
            let [title_area, _, input_row] = vertical.areas(inner_area);

            // Title
            let title = Paragraph::new("Adjust Date/Time for Selected Commits")
                .alignment(Alignment::Center);
            frame.render_widget(title, title_area);

            let horizontal = Layout::horizontal([
                Constraint::Fill(1),
                Constraint::Length(12),
                Constraint::Length(12),
                Constraint::Length(12),
                Constraint::Length(12),
                Constraint::Length(12),
                Constraint::Length(12),
                Constraint::Fill(1),
            ]);
            let [
                _,
                year_area,
                month_area,
                day_area,
                hour_area,
                minute_area,
                second_area,
                _,
            ] = horizontal.areas(input_row);

            // Helper function to render adjustment field
            let render_field =
                |frame: &mut Frame, area: Rect, label: &str, value: i32, is_focused: bool| {
                    let value_text = if value >= 0 {
                        format!("+{}", value)
                    } else {
                        value.to_string()
                    };
                    let widget = Paragraph::new(value_text)
                        .alignment(Alignment::Center)
                        .block(
                            Block::new()
                                .borders(Borders::ALL)
                                .title(label)
                                .title_alignment(Alignment::Center)
                                .border_style(if is_focused {
                                    Style::default().fg(Color::Yellow)
                                } else {
                                    Style::default()
                                }),
                        );
                    frame.render_widget(widget, area);
                };

            render_field(
                frame,
                year_area,
                "Year",
                app.date_adjustment_year,
                app.focused_area == FocusedArea::ControlArea
                    && app.focused_edit_date_area == FocusedEditDateArea::YearInput,
            );
            render_field(
                frame,
                month_area,
                "Month",
                app.date_adjustment_month,
                app.focused_area == FocusedArea::ControlArea
                    && app.focused_edit_date_area == FocusedEditDateArea::MonthInput,
            );
            render_field(
                frame,
                day_area,
                "Day",
                app.date_adjustment_day,
                app.focused_area == FocusedArea::ControlArea
                    && app.focused_edit_date_area == FocusedEditDateArea::DayInput,
            );
            render_field(
                frame,
                hour_area,
                "Hour",
                app.date_adjustment_hour,
                app.focused_area == FocusedArea::ControlArea
                    && app.focused_edit_date_area == FocusedEditDateArea::HourInput,
            );
            render_field(
                frame,
                minute_area,
                "Minute",
                app.date_adjustment_minute,
                app.focused_area == FocusedArea::ControlArea
                    && app.focused_edit_date_area == FocusedEditDateArea::MinuteInput,
            );
            render_field(
                frame,
                second_area,
                "Second",
                app.date_adjustment_second,
                app.focused_area == FocusedArea::ControlArea
                    && app.focused_edit_date_area == FocusedEditDateArea::SecondInput,
            );
        }
        _ => {}
    }
}
fn render_footer_area(app: &App, frame: &mut Frame, area: Rect) {
    let mode_name = app.mode.display_name();
    let footer_text = format!("{} Mode | Ctrl+h to show keys", mode_name);

    frame.render_widget(Line::from(footer_text).centered(), area);
}

fn render_edit_single_commit_area(app: &App, frame: &mut Frame, area: Rect) {
    let commit = &app.commit_items[app.graph_area_vertical_scroll].commit;

    let vertical = Layout::vertical([Length(3), Length(3), Length(3), Fill(1)]);
    let [info_area, message_area, date_time_area, _] = vertical.areas(area);

    // Render commit info
    let commit_info = format!(
        "Editing Commit: ({}) {}",
        commit.id.chars().take(8).collect::<String>(),
        commit.date.format("%b %d %Y %H:%M:%S"),
    );
    let info_paragraph = Paragraph::new(vec![Line::from(""), Line::from(commit_info).centered()])
        .block(Block::new().borders(Borders::NONE));
    frame.render_widget(info_paragraph, info_area);

    // Render message input
    let message_focused =
        app.focused_edit_single_commit_area == FocusedEditSingleCommitArea::MessageInput;
    let message_text_with_cursor = if message_focused {
        let mut text = app.single_commit_message_input.clone();
        let byte_idx = char_to_byte_index(&text, app.single_commit_message_cursor);
        text.insert(byte_idx, '│');
        text
    } else {
        app.single_commit_message_input.clone()
    };

    let message_paragraph = Paragraph::new(message_text_with_cursor.as_str()).block(
        Block::new()
            .borders(Borders::ALL)
            .title(" Commit Message ")
            .title_alignment(Alignment::Center)
            .border_style(if message_focused {
                Style::default().fg(Color::Yellow)
            } else {
                Style::default()
            }),
    );
    frame.render_widget(message_paragraph, message_area);

    let horizontal = Layout::horizontal([Ratio(1, 2); 2]);
    let [date_input_area, time_input_area] = horizontal.areas(date_time_area);

    // Render date input
    let date_focused =
        app.focused_edit_single_commit_area == FocusedEditSingleCommitArea::DateInput;
    let date_text_with_cursor = if date_focused {
        let mut text = app.single_commit_date_input.clone();
        let byte_idx = char_to_byte_index(&text, app.single_commit_date_cursor);
        text.insert(byte_idx, '│');
        text
    } else {
        app.single_commit_date_input.clone()
    };

    let date_paragraph = Paragraph::new(date_text_with_cursor.as_str()).block(
        Block::new()
            .borders(Borders::ALL)
            .title(" Date (YYYY-MM-DD) ")
            .title_alignment(Alignment::Center)
            .border_style(if date_focused {
                Style::default().fg(Color::Yellow)
            } else {
                Style::default()
            }),
    );
    frame.render_widget(date_paragraph, date_input_area);

    // Render time input
    let time_focused =
        app.focused_edit_single_commit_area == FocusedEditSingleCommitArea::TimeInput;
    let time_text_with_cursor = if time_focused {
        let mut text = app.single_commit_time_input.clone();
        let byte_idx = char_to_byte_index(&text, app.single_commit_time_cursor);
        text.insert(byte_idx, '│');
        text
    } else {
        app.single_commit_time_input.clone()
    };

    let time_paragraph = Paragraph::new(time_text_with_cursor.as_str()).block(
        Block::new()
            .borders(Borders::ALL)
            .title(" Time (HH:MM:SS) ")
            .title_alignment(Alignment::Center)
            .border_style(if time_focused {
                Style::default().fg(Color::Yellow)
            } else {
                Style::default()
            }),
    );
    frame.render_widget(time_paragraph, time_input_area);
}

fn render_edit_mode_select_popup(app: &App, frame: &mut Frame, selected_commit_cnt: usize) {
    frame.render_widget(Clear, frame.area());

    let area = popup_area(frame.area(), 35, 8);
    let text = Paragraph::new(vec![
        Line::from("Edit Single Commit")
            .centered()
            .style(if selected_commit_cnt == 1 {
                if app.edit_mode_select_popup_cursor == 0 {
                    Style::default().fg(Color::Yellow)
                } else {
                    Style::default()
                }
            } else {
                Style::default().fg(Color::DarkGray)
            }),
        Line::from("Edit Commit Message(Multiple)")
            .centered()
            .style(if app.edit_mode_select_popup_cursor == 1 {
                Style::default().fg(Color::Yellow)
            } else {
                Style::default()
            }),
        Line::from("Edit Commit Date(Multiple)").centered().style(
            if app.edit_mode_select_popup_cursor == 2 {
                Style::default().fg(Color::Yellow)
            } else {
                Style::default()
            },
        ),
        Line::from(""),
        Line::from("Enter: Confirm").centered(),
        Line::from("Esc: Cancel").centered(),
    ])
    .centered()
    .block(
        Block::new()
            .borders(Borders::ALL)
            .title(Line::from(" Select Edit Mode ").centered()),
    );

    frame.render_widget(text, area);
}

fn render_alert_popup(app: &App, frame: &mut Frame) {
    frame.render_widget(Clear, frame.area());

    let area = popup_area(frame.area(), 50, 5);
    let text = Paragraph::new(vec![
        Line::from(app.alert_popup_message.clone()).centered(),
        Line::from(""),
        Line::from("(Press any key)"),
    ])
    .centered()
    .block(
        Block::new()
            .borders(Borders::ALL)
            .title(Line::from(" Alert ").centered()),
    );

    frame.render_widget(text, area);
}

fn render_confirm_popup(app: &App, frame: &mut Frame) {
    frame.render_widget(Clear, frame.area());

    let area = popup_area(frame.area(), 40, 6);
    let text = Paragraph::new(vec![
        Line::from(app.confirm_popup_message.clone()).centered(),
        Line::from(""),
        Line::from("Enter: Confirm").centered(),
        Line::from("Esc: Cancel").centered(),
    ])
    .centered()
    .block(
        Block::new()
            .borders(Borders::ALL)
            .title(Line::from(" Confirm ").centered())
            .border_style(Style::default().fg(Color::Yellow)),
    );

    frame.render_widget(text, area);
}

fn render_help_popup(app: &App, frame: &mut Frame) {
    frame.render_widget(Clear, frame.area());

    let key_bindings = app.mode.get_key_bindings();

    // Calculate popup height based on key bindings count
    let popup_height = (key_bindings.len() as u16) + 6; // title + padding + bindings + footer
    let popup_area = popup_area(frame.area(), 50, popup_height);

    // Create help content
    let mut lines = vec![
        Line::from(format!("{} Mode - Key Bindings", app.mode.display_name())).centered(),
        Line::from(""),
    ];

    for (key, description) in key_bindings {
        lines.push(Line::from(format!("  {:20} {}", key, description)).style(Style::default()));
    }

    lines.push(Line::from(""));
    lines.push(Line::from("(Press any key)").centered());

    let help_text = Paragraph::new(lines).block(
        Block::new()
            .borders(Borders::ALL)
            .title(" Help ")
            .title_alignment(Alignment::Center),
    );

    frame.render_widget(help_text, popup_area);
}

pub fn popup_area(area: Rect, width: u16, height: u16) -> Rect {
    let vertical =
        Layout::vertical([ratatui::layout::Constraint::Length(height)]).flex(Flex::Center);
    let horizontal =
        Layout::horizontal([ratatui::layout::Constraint::Length(width)]).flex(Flex::Center);
    let [area] = vertical.areas(area);
    let [area] = horizontal.areas(area);
    area
}
