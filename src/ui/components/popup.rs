use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Flex, Layout, Rect},
    style::{Color, Style},
    text::Line,
    widgets::{Block, Borders, Clear, Paragraph, Wrap},
};

use crate::ui::{
    App,
    app::{Dialog, EditChoice, EditMenu},
};

pub fn render_popups(app: &App, frame: &mut Frame) {
    match &app.dialog {
        Some(Dialog::EditMode(menu)) => render_edit_mode_select_popup(frame, menu),
        Some(Dialog::Alert(message)) => render_alert_popup(frame, message),
        Some(Dialog::Confirm { plan, message }) => {
            render_confirm_popup(frame, message, plan.signatures_removed);
        }
        Some(Dialog::Help) => render_help_popup(app, frame),
        None => {}
    }
}

fn render_edit_mode_select_popup(frame: &mut Frame, menu: &EditMenu) {
    frame.render_widget(Clear, frame.area());

    let area = popup_area(frame.area(), 35, 8);
    let mut lines: Vec<_> = EditChoice::ALL
        .into_iter()
        .map(|choice| {
            let label = match choice {
                EditChoice::Single => "Edit Single Commit",
                EditChoice::Message => "Edit Commit Message(Multiple)",
                EditChoice::Date => "Edit Commit Date(Multiple)",
            };
            let style = if !menu.allows(choice) {
                Style::default().fg(Color::DarkGray)
            } else if menu.selected() == choice {
                Style::default().fg(Color::Yellow)
            } else {
                Style::default()
            };
            Line::from(label).centered().style(style)
        })
        .collect();
    lines.extend([
        Line::from(""),
        Line::from("Enter: Confirm").centered(),
        Line::from("Esc: Cancel").centered(),
    ]);
    let text = Paragraph::new(lines).centered().block(
        Block::new()
            .borders(Borders::ALL)
            .title(Line::from(" Select Edit Mode ").centered()),
    );

    frame.render_widget(text, area);
}

fn render_alert_popup(frame: &mut Frame, message: &str) {
    frame.render_widget(Clear, frame.area());

    let area = popup_area(frame.area(), 70, 8);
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

    let key_bindings = app.mode.key_bindings();

    // Calculate popup height based on key bindings count
    let popup_height = (key_bindings.len() as u16) + 6; // title + padding + bindings + footer
    let area = popup_area(frame.area(), 50, popup_height);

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

/// Calculate a centered popup area within the given area
fn popup_area(area: Rect, width: u16, height: u16) -> Rect {
    let vertical = Layout::vertical([Constraint::Length(height)]).flex(Flex::Center);
    let horizontal = Layout::horizontal([Constraint::Length(width)]).flex(Flex::Center);
    let [area] = vertical.areas(area);
    let [area] = horizontal.areas(area);
    area
}
