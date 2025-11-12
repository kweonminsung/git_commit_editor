use ratatui::{
    Frame,
    layout::{
        Alignment, Constraint::{Fill, Length, Ratio}, Flex, Layout, Rect
    },
    style::{Color, Style},
    symbols::scrollbar,
    text::Line,
    widgets::{Block, Borders, Clear, List, ListItem, Paragraph, Scrollbar, ScrollbarOrientation},
};

use crate::ui::types::FocusedArea;

use super::{App, Mode};

pub fn draw(app: &mut App, frame: &mut Frame) {
    let selected_commit_cnt = app.count_selected_commits();

    let vertical = Layout::vertical([
        Fill(1),
        if app.mode == Mode::ViewCommits {
            Length(1)
        } else {
            Length(0)
        },
        if app.mode != Mode::ViewCommits {
            Length(10)
        } else {
            Length(0)
        },
        Length(1),
    ]);

    let [graph_area, graph_info_area, control_area, footer_area] = vertical.areas(frame.area());

    render_graph_area(app, frame, graph_area);
    if app.mode == Mode::ViewCommits {
        render_graph_area(app, frame, graph_area);
        render_graph_info_area(frame, graph_info_area, selected_commit_cnt);
    } else {
        render_graph_with_diff(app, frame, graph_area);
        render_control_area(app, frame, control_area);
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
                "{} | {}",
                item.commit.date.format("%b %d %Y %H:%M:%S"),
                item.commit.message
            );

            if index == app.graph_area_scroll {
                ListItem::new(Line::from(text).style(Style::default().bg(Color::Yellow).fg(Color::Black)))
            }
            else if item.selected {
                ListItem::new(Line::from(text).style(Style::default().bg(Color::Blue).fg(Color::White)))
            } else {
                ListItem::new(Line::from(text).style(Style::default().bg(Color::Reset).fg(Color::Reset)))
            }
        })
        .collect();

    let list = List::new(items)
        .block(
            Block::new()
            .borders(Borders::ALL)
            .title(" Commits ")
            .title_alignment(Alignment::Center)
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
                "{} | {}",
                item.commit.date.format("%b %d %Y %H:%M:%S"),
                item.commit.message
            );

            if app.focused_area == FocusedArea::GraphArea && index == app.graph_area_scroll {
                ListItem::new(Line::from(text).style(Style::default().bg(Color::Yellow).fg(Color::Black)))
            }
            else if item.selected {
                ListItem::new(Line::from(text).style(Style::default().bg(Color::Blue).fg(Color::White)))
            } else {
                ListItem::new(Line::from(text).style(Style::default().bg(Color::Reset).fg(Color::Reset)))
            }
        })
        .collect();

    let list_origin = List::new(items.clone())
        .block(
            Block::new()
            .borders(Borders::ALL)
            .title(" Before ")
            .title_alignment(Alignment::Center)
            .border_style(Style::default().fg(
        if app.focused_area == FocusedArea::GraphArea {
                    Color::Yellow
                } else {
                    Color::White
                }
            ))
        );

    // TODO: Add item changing logic
    let changed_items = items;

    let list_result = List::new(changed_items)
        .block(
            Block::new()
            .borders(Borders::ALL)
            .title(" After ")
            .title_alignment(Alignment::Center)
            .border_style(Style::default().fg(Color::Red).bg(Color::Reset))
        );

    let horizontal = Layout::horizontal([Ratio(1, 2) ; 2]);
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
    frame.render_widget(
        Paragraph::new(vec![
            Line::from("Horizontal Layout Example. Press q to quit").centered(),
            Line::from("Each line has 2 constraints, plus Min(0) to fill the remaining space."),
            Line::from("E.g. the second line of the Len/Min box is [Length(2), Min(2), Min(0)]"),
            Line::from("Note: constraint labels that don't fit are truncated"),
        ])
        .block(Block::new().borders(Borders::ALL).border_style(Style::default().fg(
            if app.focused_area == FocusedArea::ControlArea {
                Color::Yellow
            } else {
                Color::White
            }
        ))),
        area,
    );
}

fn render_footer_area(app: &App, frame: &mut Frame, area: Rect) {
    frame.render_widget(
        Line::from(match app.mode {
            Mode::ViewCommits => {
                "View Mode: ↑ ↓ to move | Space to select | Enter to Edit | Esc to quit"
            }
            Mode::EditMessage => "Edit Message Mode: Enter to save | Esc to cancel",
            Mode::EditSingleDate => "Edit Single Date Mode: Enter to save | Esc to cancel",
            Mode::EditMutipleDate => "Edit Multiple Date Mode: Enter to save | Esc to cancel",
        })
        .centered(),
        area,
    );
}

fn render_edit_mode_select_popup(app: &App, frame: &mut Frame, selected_commit_cnt: usize) {
    frame.render_widget(Clear, frame.area());

    let area = popup_area(frame.area(), 35, 7);
    let text = Paragraph::new(vec![
        Line::from("Edit Commit Message").centered().style(
            if app.edit_mode_select_popup_cursor == 0 {
                Style::default().fg(Color::Yellow)
            } else {
                Style::default()
            },
        ),
        Line::from("Edit Commit Date(Single)")
            .centered()
            .style(if selected_commit_cnt == 1 {
                if app.edit_mode_select_popup_cursor == 1 {
                    Style::default().fg(Color::Yellow)
                } else {
                    Style::default()
                }
            } else {
                Style::default().fg(Color::DarkGray)
            }),
        Line::from("Edit Commit Date(Multiple)")
            .centered()
            .style(if selected_commit_cnt > 1 {
                if app.edit_mode_select_popup_cursor == 2 {
                    Style::default().fg(Color::Yellow)
                } else {
                    Style::default()
                }
            } else {
                Style::default().fg(Color::DarkGray)
            }),
        Line::from(""),
        Line::from("(Esc to cancel)").centered(),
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
        Line::from("(Enter or Esc)").centered(),
    ])
    .centered()
    .block(
        Block::new()
            .borders(Borders::ALL)
            .title(Line::from(" Alert ").centered()),
    );

    frame.render_widget(text, area);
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
