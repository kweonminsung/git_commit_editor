mod handler;
mod constants;

use crossterm::event::{Event, EventStream, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use futures::{FutureExt, StreamExt};
use ratatui::{
    DefaultTerminal, Frame, layout::{Constraint::{Fill, Length}, Layout}, text::Line, widgets::{Block, Borders, Paragraph}
};

use crate::{error::Error, ui::constants::COMMITS};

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

#[derive(Debug, Default)]
pub struct App {
    /// Is the application running?
    running: bool,
    // Event stream.
    event_stream: EventStream,

    /// Currently focused area index.
    focus_area: FocusArea,
    /// Scroll position for the graph area.
    graph_area_scroll: usize,
}

impl App {
    pub fn new() -> Self {
        Self::default()
    }

    pub async fn run(mut self, mut terminal: DefaultTerminal) -> Result<(), Error> {
        self.running = true;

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

        // Graph area
        let paragraph = Paragraph::new(COMMITS.iter().map(|&c| Line::from(c)).collect::<Vec<Line>>())
            .block(Block::new().borders(Borders::ALL))
            .scroll((0, 0));

        frame.render_widget(
        paragraph,
            graph_area,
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
                    FocusArea::Graph => "Graph Area",
                    FocusArea::Control => "Control Area",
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
                }
            },
            (_, KeyCode::Down) => {
                if self.focus_area == FocusArea::Graph {
                    self.graph_area_scroll += 1;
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