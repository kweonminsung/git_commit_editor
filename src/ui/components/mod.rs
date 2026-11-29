mod graph;
mod popup;
mod util;

use ratatui::Frame;

use super::App;

pub fn draw(app: &mut App, frame: &mut Frame) {
    graph::render_frame(app, frame);
    popup::render_popups(app, frame);
}
