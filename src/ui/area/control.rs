use ratatui::{Frame, layout::Rect, text::Line, widgets::{Block, Borders, Paragraph}};

pub fn render(frame: &mut Frame, area: Rect) {
    let block = Block::new()
        .borders(Borders::ALL);

    frame.render_widget(
             Paragraph::new(vec![
            Line::from("Horizontal Layout Example. Press q to quit").centered(),
            Line::from("Each line has 2 constraints, plus Min(0) to fill the remaining space."),
            Line::from("E.g. the second line of the Len/Min box is [Length(2), Min(2), Min(0)]"),
            Line::from("Note: constraint labels that don't fit are truncated"),
        ]).block(block),
            area,
        )
}