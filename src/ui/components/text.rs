use std::borrow::Cow;

use ratatui::text::Span;
use unicode_segmentation::UnicodeSegmentation;

pub(super) fn display(text: &str) -> Cow<'_, str> {
    if !text.chars().any(char::is_control) {
        return Cow::Borrowed(text);
    }
    Cow::Owned(
        text.chars()
            .map(|character| match character {
                '\t' => '⇥',
                character if character.is_control() => '�',
                character => character,
            })
            .collect(),
    )
}

pub(super) fn width(text: &str) -> usize {
    Span::raw(text).width()
}

pub(super) fn window(text: &str, start_column: usize, columns: usize) -> String {
    let end_column = start_column + columns;
    let mut column = 0;
    let mut visible = String::new();
    for grapheme in text.graphemes(true) {
        let next_column = column + width(grapheme);
        if next_column > end_column {
            break;
        }
        if column >= start_column {
            visible.push_str(grapheme);
        } else if next_column > start_column {
            visible.extend(std::iter::repeat_n(' ', next_column - start_column));
        }
        column = next_column;
    }
    visible
}
