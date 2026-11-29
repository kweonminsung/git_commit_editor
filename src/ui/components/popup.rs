use ratatui::{
    Frame,
    layout::{Constraint::Length, Flex, Layout, Rect},
    style::{Color, Style},
    text::Line,
    widgets::{Block, Borders, Clear, Paragraph, Wrap},
};

use super::text;
use crate::ui::{
    App,
    app::{Dialog, EditChoice, EditMenu},
};

pub(super) fn render(app: &App, frame: &mut Frame) -> usize {
    let scroll = app.dialog_scroll;
    match &app.dialog {
        Some(Dialog::EditMode(menu)) => render_menu(frame, menu),
        Some(Dialog::Alert(message)) => {
            let lines = message
                .split('\n')
                .map(|line| Line::from(text::display(line)))
                .collect();
            render_panel(frame, "Alert", 72, lines, "Esc Close", scroll)
        }
        Some(Dialog::Confirm { plan, message }) => {
            let commits = plan.commit_count();
            let branches = plan.branch_count();
            let signatures = plan.signatures_removed;
            let mut lines = vec![
                Line::from(message.as_str()),
                Line::from(format!("{} rewritten", count(commits, "commit", "commits"))),
                Line::from(format!(
                    "{} updated",
                    count(branches, "local branch", "local branches")
                )),
            ];
            if signatures != 0 {
                lines.push(Line::from(format!(
                    "{} removed",
                    count(signatures, "signature", "signatures")
                )));
            }
            render_panel(
                frame,
                "Confirm rewrite",
                64,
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
                .map(Line::from)
                .collect();
            render_panel(frame, "Keys", 54, lines, "Esc Close", scroll)
        }
        None => 0,
    }
}

fn render_menu(frame: &mut Frame, menu: &EditMenu) -> usize {
    let lines = menu
        .choices()
        .iter()
        .map(|&choice| {
            let focused = choice == menu.selected();
            let label = match choice {
                EditChoice::Single => "Single commit",
                EditChoice::Message => "Replace messages",
                EditChoice::Date => "Adjust dates",
            };
            let mark = if focused { '>' } else { ' ' };
            let style = if focused {
                Style::default().fg(Color::Yellow)
            } else {
                Style::default()
            };
            Line::styled(format!("{mark} {label}"), style)
        })
        .collect();
    render_panel(
        frame,
        "Select edit mode",
        34,
        lines,
        "Enter Choose  Esc Cancel",
        0,
    )
}

fn render_panel(
    frame: &mut Frame,
    title: &str,
    preferred_width: u16,
    lines: Vec<Line<'_>>,
    footer: &str,
    scroll: usize,
) -> usize {
    let bounds = frame.area();
    let width = preferred_width.min(bounds.width.saturating_sub(2));
    let height_limit = bounds.height.saturating_sub(2);
    let body = Paragraph::new(lines).wrap(Wrap { trim: false });
    let lines = body.line_count(width.saturating_sub(2));
    let height = u16::try_from(lines.saturating_add(3))
        .unwrap_or(u16::MAX)
        .min(height_limit);
    let area = centered(bounds, width, height);
    let block = Block::new()
        .borders(Borders::ALL)
        .title(format!(" {title} "));
    let [body_area, footer_area] =
        Layout::vertical([Length(height - 3), Length(1)]).areas(block.inner(area));
    let max_scroll = lines
        .saturating_sub(usize::from(body_area.height))
        .min(usize::from(u16::MAX));

    frame.render_widget(Clear, area);
    frame.render_widget(block, area);
    frame.render_widget(body.scroll((scroll.min(max_scroll) as u16, 0)), body_area);
    let scroll_footer = format!("↑/↓ Scroll  {footer}");
    let footer = if max_scroll > 0 && text::width(&scroll_footer) <= usize::from(footer_area.width)
    {
        scroll_footer
    } else {
        footer.to_owned()
    };
    frame.render_widget(Line::from(footer), footer_area);
    max_scroll
}

fn centered(bounds: Rect, width: u16, height: u16) -> Rect {
    let [vertical] = Layout::vertical([Length(height)])
        .flex(Flex::Center)
        .areas(bounds);
    let [area] = Layout::horizontal([Length(width)])
        .flex(Flex::Center)
        .areas(vertical);
    area
}

fn count(value: usize, singular: &str, plural: &str) -> String {
    format!("{value} {}", if value == 1 { singular } else { plural })
}
