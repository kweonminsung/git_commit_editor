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

use crate::ui::types::{FocusedArea, FocusedEditMessageArea, FocusedEditSingleCommitArea};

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
            Mode::EditMutipleDate => Length(10),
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
        .graph_area_scroll
        .min(app.commit_items_cnt.saturating_sub(visible_cnt));
    let end = (start + visible_cnt).min(app.commit_items_cnt);
    let visible_commits = &app.commit_items[start..end];

    let items: Vec<ListItem> = visible_commits
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let index = start + i;
            let text = format!(
                " ({}) {} | {}",
                item.commit.id.chars().take(8).collect::<String>(),
                item.commit.date.format("%b %d %Y %H:%M:%S"),
                item.commit.message
            );

            if index == app.graph_area_scroll {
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

    app.graph_area_scroll_state = app
        .graph_area_scroll_state
        .content_length(app.commit_items_cnt)
        .viewport_content_length(visible_cnt)
        .position(app.graph_area_scroll);

    frame.render_widget(list, area);
    frame.render_stateful_widget(
        Scrollbar::new(ScrollbarOrientation::VerticalRight)
            .symbols(scrollbar::VERTICAL)
            .begin_symbol(None)
            .track_symbol(None)
            .end_symbol(None),
        area,
        &mut app.graph_area_scroll_state,
    );
}

fn render_graph_with_diff(app: &mut App, frame: &mut Frame, area: Rect) {
    let visible_cnt = area.height.saturating_sub(2) as usize;
    let start = app
        .graph_area_scroll
        .min(app.commit_items_cnt.saturating_sub(visible_cnt));
    let end = (start + visible_cnt).min(app.commit_items_cnt);
    let visible_commits = &app.commit_items[start..end];

    let items: Vec<ListItem> = visible_commits
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let index = start + i;
            let text = format!(
                " ({}) {} | {}",
                item.commit.id.chars().take(8).collect::<String>(),
                item.commit.date.format("%b %d %Y %H:%M:%S"),
                item.commit.message
            );

            if app.focused_area == FocusedArea::GraphArea && index == app.graph_area_scroll {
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

            // Apply message filter
            let filtered_message = if item.selected {
                app.apply_message_filter(&item.commit.message)
            } else {
                item.commit.message.clone()
            };

            let text = format!(
                " {} | {}",
                item.commit.date.format("%b %d %Y %H:%M:%S"),
                filtered_message
            );

            // Check if message changed
            let message_changed = item.selected && filtered_message != item.commit.message;

            if app.focused_area == FocusedArea::GraphArea && index == app.graph_area_scroll {
                ListItem::new(
                    Line::from(text).style(Style::default().bg(Color::Yellow).fg(Color::Black)),
                )
            } else if message_changed {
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

    app.graph_area_scroll_state = app
        .graph_area_scroll_state
        .content_length(app.commit_items_cnt)
        .viewport_content_length(visible_cnt)
        .position(app.graph_area_scroll);

    // Render original graph area
    frame.render_widget(list_origin, origin_area);
    frame.render_stateful_widget(
        Scrollbar::new(ScrollbarOrientation::VerticalRight)
            .symbols(scrollbar::VERTICAL)
            .begin_symbol(None)
            .track_symbol(None)
            .end_symbol(None),
        origin_area,
        &mut app.graph_area_scroll_state,
    );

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
        _ => {}
    }
}

fn render_footer_area(app: &App, frame: &mut Frame, area: Rect) {
    let mode_name = app.mode.display_name();
    let footer_text = format!("{} Mode | Ctrl+h to show keys", mode_name);

    frame.render_widget(Line::from(footer_text).centered(), area);
}

fn render_edit_single_commit_area(app: &App, frame: &mut Frame, area: Rect) {
    let commit = &app.commit_items[app.graph_area_scroll].commit;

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
    let popup_area = popup_area(frame.area(), 45, popup_height);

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
