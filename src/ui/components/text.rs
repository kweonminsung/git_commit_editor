use std::borrow::Cow;

use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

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
    text.width()
}

pub(super) fn window(text: &str, start: usize, width: usize) -> String {
    let end = start + width;
    let mut column = 0;
    let mut visible = String::new();
    for grapheme in text.graphemes(true) {
        let next = column + grapheme.width();
        if next > end {
            break;
        }
        if column >= start {
            visible.push_str(grapheme);
        } else if next > start {
            visible.extend(std::iter::repeat_n(' ', next - start));
        }
        column = next;
    }
    visible
}
