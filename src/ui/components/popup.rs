use ratatui::{
    Frame,
    layout::{Alignment, Constraint::Length, Flex, Layout, Rect},
    style::{Color, Style},
    text::Line,
    widgets::{Block, Borders, Clear, Padding, Paragraph, Wrap},
};

use super::super::{
    App,
    app::{Dialog, EditChoice, EditMenu},
};
use super::text;

pub(super) fn render(frame: &mut Frame, app: &App<'_>) -> usize {
    let scroll = app.dialog_scroll;
    match &app.dialog {
        Some(Dialog::EditMode(menu)) => render_menu(frame, menu),
        Some(Dialog::Alert(message)) => {
            let lines = message
                .split('\n')
                .map(|line| Line::from(text::display(line)))
                .collect();
            render_panel(frame, panel("Alert"), 70, lines, "Esc Close", scroll)
        }
        Some(Dialog::Confirm { plan, message }) => {
            let commit_count = plan.commit_count();
            let branch_count = plan.branch_count();
            let signature_count = plan.signatures_removed();
            let mut lines = vec![
                Line::from(message.as_str()),
                Line::from(format!(
                    "{} rewritten",
                    count_label(commit_count, "commit", "commits")
                )),
                Line::from(format!(
                    "{} updated",
                    count_label(branch_count, "local branch", "local branches")
                )),
            ];
            if signature_count != 0 {
                lines.push(Line::from(format!(
                    "{} removed",
                    count_label(signature_count, "signature", "signatures")
                )));
            }
            render_panel(
                frame,
                panel("Confirm").border_style(Style::default().fg(Color::Yellow)),
                60,
                lines,
                "Ctrl+S Apply  Esc Cancel",
                scroll,
            )
        }
        Some(Dialog::Help) => {
            let lines = app
                .mode
                .key_bindings()
                .iter()
                .copied()
                .map(|key| Line::from(key).left_aligned())
                .collect();
            render_panel(frame, panel("Help"), 50, lines, "Esc Close", scroll)
        }
        None => 0,
    }
}

fn render_menu(frame: &mut Frame, menu: &EditMenu) -> usize {
    let wide = frame.area().width >= 37;
    let lines = EditChoice::ALL
        .into_iter()
        .map(|choice| {
            let label = match choice {
                EditChoice::Single => "Edit Single Commit",
                EditChoice::Message if wide => "Edit Commit Message (Multiple)",
                EditChoice::Message => "Edit Commit Message",
                EditChoice::Date if wide => "Edit Commit Date (Multiple)",
                EditChoice::Date => "Edit Commit Date",
            };
            let style = if !menu.choices().contains(&choice) {
                Style::default().fg(Color::DarkGray)
            } else if choice == menu.selected() {
                Style::default().fg(Color::Yellow)
            } else {
                Style::default()
            };
            Line::styled(label, style)
        })
        .collect();
    render_panel(
        frame,
        panel("Select Edit Mode"),
        36,
        lines,
        "Enter Choose  Esc Cancel",
        0,
    )
}

fn render_panel(
    frame: &mut Frame,
    block: Block<'_>,
    preferred_width: u16,
    lines: Vec<Line<'_>>,
    footer: &str,
    scroll: usize,
) -> usize {
    let bounds = frame.area();
    let width = preferred_width.min(bounds.width.saturating_sub(2));
    let height_limit = bounds.height.saturating_sub(2);
    let body = Paragraph::new(lines).centered().wrap(Wrap { trim: false });
    let line_count = body.line_count(width.saturating_sub(4));
    let height = u16::try_from(line_count.saturating_add(3))
        .unwrap_or(u16::MAX)
        .min(height_limit);
    let area = centered_area(bounds, width, height);
    let [body_area, footer_area] =
        Layout::vertical([Length(height - 3), Length(1)]).areas(block.inner(area));
    let max_scroll = line_count
        .saturating_sub(usize::from(body_area.height))
        .min(usize::from(u16::MAX));

    frame.render_widget(Clear, bounds);
    frame.render_widget(block, area);
    frame.render_widget(body.scroll((scroll.min(max_scroll) as u16, 0)), body_area);
    let scroll_footer = format!("↑/↓ Scroll  {footer}");
    let footer = if max_scroll > 0 && text::width(&scroll_footer) <= usize::from(footer_area.width)
    {
        scroll_footer
    } else {
        footer.to_owned()
    };
    frame.render_widget(Line::from(footer).centered(), footer_area);
    max_scroll
}

fn panel(title: &str) -> Block<'static> {
    Block::new()
        .borders(Borders::ALL)
        .title(format!(" {title} "))
        .title_alignment(Alignment::Center)
        .padding(Padding::horizontal(1))
}

fn centered_area(bounds: Rect, width: u16, height: u16) -> Rect {
    let [vertical] = Layout::vertical([Length(height)])
        .flex(Flex::Center)
        .areas(bounds);
    let [area] = Layout::horizontal([Length(width)])
        .flex(Flex::Center)
        .areas(vertical);
    area
}

fn count_label(count: usize, singular: &str, plural: &str) -> String {
    format!("{count} {}", if count == 1 { singular } else { plural })
}
