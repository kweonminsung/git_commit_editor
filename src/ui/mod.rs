mod handler;

use crossterm::event::{Event, EventStream, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use futures::{FutureExt, StreamExt};
use ratatui::{
    DefaultTerminal, Frame, layout::{Constraint::{Fill, Length}, Layout}, style::{Color, Style}, symbols::scrollbar, text::Line, widgets::{Block, Borders, List, ListItem, Paragraph, Scrollbar, ScrollbarOrientation, ScrollbarState}
};

use crate::{error::Error, git::Commit};
use crate::git;

#[derive(Debug, PartialEq)]
pub enum FocusArea {
    Graph,
    Control,
}
impl Default for FocusArea {
    fn default() -> Self {
        FocusArea::Graph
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

    /// Currently focused area index.
    focus_area: FocusArea,
    /// Scroll state for the graph area.
    graph_area_scroll_state: ScrollbarState,
    /// Scroll position for the graph area.
    graph_area_scroll: usize,

    /// List of commit items.
    commit_items: Vec<CommitItem>,
    /// Total count of commit items.
    commit_items_cnt: usize,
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
        let vertical = Layout::vertical([
            Fill(1),
            Length(10),
            Length(1)
        ]);

        let [graph_area, control_area, footer_area] = vertical.areas(frame.area());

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

                if index == self.graph_area_scroll && self.focus_area == FocusArea::Graph {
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
                match self.focus_area {
                    FocusArea::Graph => "Graph Area: Tab to switch focus | ↑ ↓ to scroll | Space to select | Enter to edit | q to quit",
                    FocusArea::Control => "Control Area: Tab to switch focus | Enter to save | q to quit",
                }
            ).centered(),
            footer_area,
        );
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
        match (key.modifiers, key.code) {
            (_, KeyCode::Esc | KeyCode::Char('q')) | (KeyModifiers::CONTROL, KeyCode::Char('c') | KeyCode::Char('C')) => self.quit(),
            (_, KeyCode::Tab) => {
                self.focus_area = match self.focus_area {
                    FocusArea::Graph => FocusArea::Control,
                    FocusArea::Control => FocusArea::Graph,
                };
            },
            (_, KeyCode::BackTab) => {
                self.focus_area = match self.focus_area {
                    FocusArea::Graph => FocusArea::Control,
                    FocusArea::Control => FocusArea::Graph,
                };
            },
            (_, KeyCode::Up) => {
                if self.focus_area == FocusArea::Graph && self.graph_area_scroll > 0 {
                    self.graph_area_scroll -= 1;
                    self.graph_area_scroll_state = self.graph_area_scroll_state.position(self.graph_area_scroll);
                }
            },
            (_, KeyCode::Down) => {
                if self.focus_area == FocusArea::Graph && self.graph_area_scroll + 1 < self.commit_items_cnt {
                    self.graph_area_scroll += 1;
                    self.graph_area_scroll_state = self.graph_area_scroll_state.position(self.graph_area_scroll);
                }
            },
            (_, KeyCode::Char(' ')) => {
                if self.focus_area == FocusArea::Graph {
                    if let Some(item) = self.commit_items.get_mut(self.graph_area_scroll) {
                        item.selected = !item.selected;
                    }
                }
            },
            _ => {}
        }
    }

    fn quit(&mut self) {
        self.running = false;
    }
}

pub async fn initialize() -> Result<(), Error> {
    let terminal = ratatui::init();
    App::new().run(terminal).await.map_err(|e| Error::UIInitError(format!("Failed to run UI: {}", e)))?;

    ratatui::restore();
    Ok(())
}