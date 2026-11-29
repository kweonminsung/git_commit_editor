use ratatui::{
    Frame,
    layout::Alignment,
    style::{Color, Style},
    text::Line,
    widgets::{Block, Borders, Clear, Paragraph, Wrap},
};

use super::util::popup_area;
use crate::ui::App;

pub fn render_popups(app: &App, frame: &mut Frame) {
    // Edit mode select popup
    if app.show_edit_mode_select_popup {
        render_edit_mode_select_popup(app, frame);
    }

    // Alert popup
    if app.show_alert_popup {
        render_alert_popup(app, frame);
    }

    // Confirm popup
    if let Some(plan) = &app.pending_rewrite {
        render_confirm_popup(app, frame, plan.signatures_removed);
    }

    // Help popup
    if app.show_help_popup {
        render_help_popup(app, frame);
    }
}

fn render_edit_mode_select_popup(app: &App, frame: &mut Frame) {
    frame.render_widget(Clear, frame.area());

    let selected_commit_cnt = app.count_selected_commits();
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

    let area = popup_area(frame.area(), 70, 8);
    let message = format!("{}\n\n(Press any key)", app.alert_popup_message);
    let text = Paragraph::new(message)
        .wrap(Wrap { trim: true })
        .centered()
        .block(
            Block::new()
                .borders(Borders::ALL)
                .title(Line::from(" Alert ").centered()),
        );

    frame.render_widget(text, area);
}

fn render_confirm_popup(app: &App, frame: &mut Frame, signatures_removed: usize) {
    frame.render_widget(Clear, frame.area());

    let mut lines = vec![Line::from(app.confirm_popup_message.as_str())];
    if signatures_removed > 0 {
        lines.push(Line::from(format!(
            "This removes signatures from {signatures_removed} commit(s)."
        )));
    }
    lines.extend([
        Line::from(""),
        Line::from("Enter: Confirm"),
        Line::from("Esc: Cancel"),
    ]);
    let area = popup_area(frame.area(), 60, lines.len() as u16 + 2);
    let text = Paragraph::new(lines)
        .wrap(Wrap { trim: true })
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
    let popup_area_rect = popup_area(frame.area(), 50, popup_height);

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

    frame.render_widget(help_text, popup_area_rect);
}
