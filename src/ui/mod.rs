mod handler;

use crossterm::{event::{Event, EventStream, KeyCode, KeyEvent, KeyEventKind, KeyModifiers}};
use futures::{FutureExt, StreamExt};
use ratatui::{
    DefaultTerminal, Frame, layout::{Constraint::{self, Fill, Length}, Flex, Layout, Rect}, style::{Color, Style}, symbols::scrollbar, text::Line, widgets::{Block, Borders, Clear, List, ListItem, Paragraph, Scrollbar, ScrollbarOrientation, ScrollbarState}
};

use crate::{error::Error, git::Commit};
use crate::git;

#[derive(Debug, PartialEq)]
pub enum Mode {
    ViewCommits,
    EditMessage,
    EditSingleDate,
    EditMutipleDate,
}
impl Default for Mode {
    fn default() -> Self {
        Mode::ViewCommits
    }
}

#[derive(Debug)]
struct CommitItem {
    selected: bool,
    commit: Commit,
}

#[derive(Debug, Default)]
pub struct App {
    /// Is the application running?
    running: bool,
    // Event stream.
    event_stream: EventStream,

    /// Current mode.
    mode: Mode,
    /// Scroll state for the graph area.
    graph_area_scroll_state: ScrollbarState,
    /// Scroll position for the graph area.
    graph_area_scroll: usize,

    /// List of commit items.
    commit_items: Vec<CommitItem>,
    /// Total count of commit items.
    commit_items_cnt: usize,

    /// Show edit mode select popup.
    show_edit_mode_select_popup: bool,
    /// Cursor position in edit mode select popup.
    edit_mode_select_popup_cursor: usize,

    /// Show alert popup.
    show_alert_popup: bool,
    /// Alert message.
    alert_popup_message: String,
}

impl App {
    pub fn new() -> Self {
        Self::default()
    }

    pub async fn run(mut self, mut terminal: DefaultTerminal) -> Result<(), Error> {
        self.running = true;

        self.commit_items = git::get_commits().await?
            .iter()
            .map(|c| CommitItem {
                selected: false,
                commit: c.clone(),
            })
            .collect();

        self.commit_items_cnt = self.commit_items.len();
        self.graph_area_scroll = self.commit_items_cnt.saturating_sub(1);

        while self.running {
            terminal.draw(|frame| self.draw(frame))
                .map_err(|e| Error::UIDrawError(format!("Failed to draw UI: {}", e)))?;
            self.handle_crossterm_events().await?;
        }
        Ok(())
    }

    #[clippy::too_many_lines]
    fn draw(&mut self, frame: &mut Frame) {
        let selected_commit_cnt = self.count_selected_commits();

        let vertical = Layout::vertical([
            Fill(1),
            if self.mode == Mode::ViewCommits {
                Length(1)
            } else {
                Length(0)
            },
            if self.mode != Mode::ViewCommits {
                Length(10)
            } else {
                Length(0)
            },
            Length(1)
        ]);

        let [graph_area, graph_info_area, control_area, footer_area] = vertical.areas(frame.area());

        let visible_cnt = graph_area.height.saturating_sub(2) as usize;
        let start = self.graph_area_scroll.min(self.commit_items_cnt.saturating_sub(visible_cnt));
        let end = (start + visible_cnt).min(self.commit_items_cnt);
        let visible_commits = &self.commit_items[start..end];

        let items: Vec<ListItem> = visible_commits
            .iter()
            .enumerate()
            .map(|(i, item)| {
                let index = start + i;
                let text = format!("{}  {} | {}", if item.selected {"🗹"} else {"☐"}, item.commit.date.format("%b %d %Y %H:%M:%S"), item.commit.message);

                if index == self.graph_area_scroll && self.mode == Mode::ViewCommits {
                    ListItem::new(Line::from(text).style(Style::default().bg(Color::Blue).fg(Color::White)))
                } else {
                    ListItem::new(Line::from(text))
                }
            }
            )
            .collect();

        // Graph area
        let list = List::new(items)
            .block(Block::new().borders(Borders::ALL));

        self.graph_area_scroll_state = self
            .graph_area_scroll_state
            .content_length(self.commit_items_cnt)
            .viewport_content_length(visible_cnt)
            .position(self.graph_area_scroll);

        frame.render_widget(list, graph_area);
        frame.render_stateful_widget(
            Scrollbar::new(ScrollbarOrientation::VerticalRight)
                .symbols(scrollbar::VERTICAL)
                .begin_symbol(None)
                .track_symbol(None)
                .end_symbol(None),
            graph_area,
            &mut self.graph_area_scroll_state,
        );

        // Graph info area
        frame.render_widget(
                Line::from(if selected_commit_cnt == 0 { "No commits selected.".to_string() } else { format!("{} commit(s) selected.", selected_commit_cnt) })
                .centered(),
            graph_info_area,
        );

        // Control area
        frame.render_widget(
             Paragraph::new(vec![
            Line::from("Horizontal Layout Example. Press q to quit").centered(),
            Line::from("Each line has 2 constraints, plus Min(0) to fill the remaining space."),
            Line::from("E.g. the second line of the Len/Min box is [Length(2), Min(2), Min(0)]"),
            Line::from("Note: constraint labels that don't fit are truncated"),
        ]).block(Block::new().borders(Borders::ALL)),
            control_area,
        );

        // Footer area
        frame.render_widget(
            Line::from(
                match self.mode {
                    Mode::ViewCommits => "View Mode: ↑ ↓ to scroll | Space to select | Enter to Edit | Esc to quit",
                    Mode::EditMessage => "Edit Message Mode: Enter to save | Esc to cancel",
                    Mode::EditSingleDate => "Edit Single Date Mode: Enter to save | Esc to cancel",
                    Mode::EditMutipleDate => "Edit Multiple Date Mode: Enter to save | Esc to cancel",
                }
            ).centered(),
            footer_area,
        );

        // Edit mode select popup
        if self.show_edit_mode_select_popup {
            frame.render_widget(Clear, frame.area());

            let area = popup_area(frame.area(), 35, 7);
            let text = Paragraph::new(vec![
                Line::from("Edit Commit Message").centered().
                    style(if self.edit_mode_select_popup_cursor == 0 { Style::default().fg(Color::Yellow) } else { Style::default() }),
                Line::from("Edit Commit Date(Single)").centered()
                    .style(
                        if selected_commit_cnt == 1 {
                            if self.edit_mode_select_popup_cursor == 1 {
                                Style::default().fg(Color::Yellow)
                            } else {
                                Style::default()
                            }
                        } else {
                            Style::default().fg(Color::DarkGray)
                        }
                    ),
                Line::from("Edit Commit Date(Multiple)").centered()
                    .style(
                        if selected_commit_cnt > 1 {
                            if self.edit_mode_select_popup_cursor == 2 {
                                Style::default().fg(Color::Yellow)
                            } else {
                                Style::default()
                            }
                        } else {
                            Style::default().fg(Color::DarkGray)
                        }
                    ),
                Line::from(""),
                Line::from("(Esc to cancel)").centered(),
            ])
                .centered()
                .block(Block::new().borders(Borders::ALL).title(Line::from(" Select Edit Mode ").centered()));

            frame.render_widget(text, area);
        }

        // Alert popup
        if self.show_alert_popup {
            frame.render_widget(Clear, frame.area());

            let area = popup_area(frame.area(), 50, 5);
            let text = Paragraph::new(vec![
                Line::from(self.alert_popup_message.clone()).centered(),
                Line::from(""),
                Line::from("(Enter or Esc)").centered(),
            ])
                .centered()
                .block(Block::new().borders(Borders::ALL).title(Line::from(" Alert ").centered()));

            frame.render_widget(text, area);
        }
    }

    async fn handle_crossterm_events(&mut self) -> Result<(), Error> {
        let event = self.event_stream.next().fuse().await;
        match event {
            Some(Ok(evt)) => {
                match evt {
                    Event::Key(key)
                        if key.kind == KeyEventKind::Press
                            => self.on_key_event(key),
                    Event::Mouse(_) => {}
                    Event::Resize(_, _) => {}
                    _ => {}
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn on_key_event(&mut self, key: KeyEvent) {
        let selected_commit_cnt = self.count_selected_commits();

        if self.show_alert_popup {
            if key.code == KeyCode::Enter || key.code == KeyCode::Esc {
                self.clear_alert_popup();
            }
            return;
        }

        if self.show_edit_mode_select_popup {
            match (key.modifiers, key.code) {
                (_, KeyCode::Up) | (_, KeyCode::Down) => {
                    self.edit_mode_select_popup_cursor = match (selected_commit_cnt, self.edit_mode_select_popup_cursor) {
                        (1, 0) => 1,
                        (1, 1) => 0,
                        (n, 0) => 2, // n >= 1
                        (n, 2) => 0,
                        _ => self.edit_mode_select_popup_cursor,
                    };
                },
                (_, KeyCode::Enter) => {
                    match self.edit_mode_select_popup_cursor {
                        0 => self.mode = Mode::EditMessage,
                        1 => self.mode = Mode::EditSingleDate,
                        2 => self.mode = Mode::EditMutipleDate,
                        _ => {}
                    }
                    self.clear_edit_mode_select_popup();
                },
                (_, KeyCode::Esc | KeyCode::Char('q')) | (KeyModifiers::CONTROL, KeyCode::Char('c') | KeyCode::Char('C')) => {
                    self.clear_edit_mode_select_popup();
                },
                _ => {}
            }
            return;
        }

        match (key.modifiers, key.code) {
            (_, KeyCode::Esc | KeyCode::Char('q')) | (KeyModifiers::CONTROL, KeyCode::Char('c') | KeyCode::Char('C')) => {
                if self.mode == Mode::ViewCommits {
                    self.quit();
                } else {
                    self.mode = Mode::ViewCommits;
                }
            },
            (_, KeyCode::Tab) => {
            },
            (_, KeyCode::BackTab) => {
            },
            (_, KeyCode::Up) => {
                match self.mode{
                    Mode::ViewCommits => {
                        if self.graph_area_scroll > 0 {
                            self.graph_area_scroll -= 1;
                            self.graph_area_scroll_state = self.graph_area_scroll_state.position(self.graph_area_scroll);
                        }
                    },
                    _ => return,
                }
            },
            (_, KeyCode::Down) => {
                match self.mode{
                    Mode::ViewCommits => {
                        if self.graph_area_scroll + 1 < self.commit_items_cnt {
                            self.graph_area_scroll += 1;
                            self.graph_area_scroll_state = self.graph_area_scroll_state.position(self.graph_area_scroll);
                        }
                    },
                    _ => return,
                }
            },
            (_, KeyCode::Char(' ')) => {
                match self.mode{
                    Mode::ViewCommits => {
                        if let Some(item) = self.commit_items.get_mut(self.graph_area_scroll) {
                            item.selected = !item.selected;
                        }
                    },
                    _ => return,
                }
            },
            (_, KeyCode::Enter) => {
                match self.mode{
                    Mode::ViewCommits => {
                        if selected_commit_cnt == 0 {
                            self.set_alert_popup("Please select at least one commit to edit.".to_string());
                            return;
                        }
                        self.set_edit_mode_select_popup();
                    },
                    _ => {
                        self.mode = Mode::ViewCommits;
                    },
                }
            },
            _ => {}
        }
    }
    
    fn count_selected_commits(&self) -> usize {
        self.commit_items.iter().filter(|item| item.selected).count()
    }

    fn set_edit_mode_select_popup(&mut self) {
        self.show_edit_mode_select_popup = true;
    }

    fn clear_edit_mode_select_popup(&mut self) {
        self.show_edit_mode_select_popup = false;
    }

    fn set_alert_popup(&mut self, message: String) {
        self.alert_popup_message = message;
        self.show_alert_popup = true;
    }

    fn clear_alert_popup(&mut self) {
        self.show_alert_popup = false;
        self.alert_popup_message.clear();
    }

    fn quit(&mut self) {
        self.running = false;
    }
}

fn popup_area(area: Rect, width: u16, height: u16) -> Rect {
    let vertical = Layout::vertical([Constraint::Length(height)]).flex(Flex::Center);
    let horizontal = Layout::horizontal([Constraint::Length(width)]).flex(Flex::Center);
    let [area] = vertical.areas(area);
    let [area] = horizontal.areas(area);
    area
}

pub async fn initialize() -> Result<(), Error> {
    let terminal = ratatui::init();
    App::new().run(terminal).await.map_err(|e| Error::UIInitError(format!("Failed to run UI: {}", e)))?;

    ratatui::restore();
    Ok(())
}