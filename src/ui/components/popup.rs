use ratatui::{
    Frame,
    layout::Alignment,
    style::{Color, Style},
    text::Line,
    widgets::{Block, Borders, Clear, Paragraph, Wrap},
};

use super::util;
use crate::ui::{App, app::Dialog};

pub fn render_popups(app: &App, frame: &mut Frame) {
    match &app.dialog {
        Some(Dialog::EditMode(cursor)) => {
            render_edit_mode_select_popup(frame, *cursor, app.count_selected_commits() == 1);
        }
        Some(Dialog::Alert(message)) => render_alert_popup(frame, message),
        Some(Dialog::Confirm { plan, message }) => {
            render_confirm_popup(frame, message, plan.signatures_removed);
        }
        Some(Dialog::Help) => render_help_popup(app, frame),
        None => {}
    }
}

fn render_edit_mode_select_popup(frame: &mut Frame, cursor: usize, single_available: bool) {
    frame.render_widget(Clear, frame.area());

    let area = util::popup_area(frame.area(), 35, 8);
    let text = Paragraph::new(vec![
        Line::from("Edit Single Commit")
            .centered()
            .style(if single_available {
                if cursor == 0 {
                    Style::default().fg(Color::Yellow)
                } else {
                    Style::default()
                }
            } else {
                Style::default().fg(Color::DarkGray)
            }),
        Line::from("Edit Commit Message(Multiple)")
            .centered()
            .style(if cursor == 1 {
                Style::default().fg(Color::Yellow)
            } else {
                Style::default()
            }),
        Line::from("Edit Commit Date(Multiple)")
            .centered()
            .style(if cursor == 2 {
                Style::default().fg(Color::Yellow)
            } else {
                Style::default()
            }),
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

fn render_alert_popup(frame: &mut Frame, message: &str) {
    frame.render_widget(Clear, frame.area());

    let area = util::popup_area(frame.area(), 70, 8);
    let message = format!("{message}\n\n(Press any key)");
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

fn render_confirm_popup(frame: &mut Frame, message: &str, signatures_removed: usize) {
    frame.render_widget(Clear, frame.area());

    let mut lines = vec![Line::from(message)];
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
    let area = util::popup_area(frame.area(), 60, lines.len() as u16 + 2);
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

    let key_bindings = app.mode.key_bindings();

    // Calculate popup height based on key bindings count
    let popup_height = (key_bindings.len() as u16) + 6; // title + padding + bindings + footer
    let area = util::popup_area(frame.area(), 50, popup_height);

    // Create help content
    let mut lines = vec![
        Line::from(format!("{} Mode - Key Bindings", app.mode.display_name())).centered(),
        Line::from(""),
    ];

    for (key, description) in key_bindings {
        lines.push(Line::from(format!("  {key:20} {description}")).style(Style::default()));
    }

    lines.push(Line::from(""));
    lines.push(Line::from("(Press any key)").centered());

    let help_text = Paragraph::new(lines).block(
        Block::new()
            .borders(Borders::ALL)
            .title(" Help ")
            .title_alignment(Alignment::Center),
    );

    frame.render_widget(help_text, area);
}
