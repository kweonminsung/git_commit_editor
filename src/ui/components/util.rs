use ratatui::{
    layout::{Constraint, Flex, Layout, Rect},
};

/// Convert character index to byte index for UTF-8 strings
pub fn char_to_byte_index(s: &str, char_idx: usize) -> usize {
    s.char_indices()
        .nth(char_idx)
        .map(|(byte_idx, _)| byte_idx)
        .unwrap_or(s.len())
}

/// Calculate a centered popup area within the given area
pub fn popup_area(area: Rect, width: u16, height: u16) -> Rect {
    let vertical =
        Layout::vertical([Constraint::Length(height)]).flex(Flex::Center);
    let horizontal =
        Layout::horizontal([Constraint::Length(width)]).flex(Flex::Center);
    let [area] = vertical.areas(area);
    let [area] = horizontal.areas(area);
    area
}
