use ratatui::{Frame, layout::Rect, text::Line};

pub fn render(frame: &mut Frame, area: Rect) {
    frame.render_widget(
            Line::from("Horizontal Layout Example. Press q to quit").centered(),
            area,
        )
}