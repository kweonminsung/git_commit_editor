mod handler;
mod area;

use crossterm::event::{Event, EventStream, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use futures::{FutureExt, StreamExt};
use ratatui::{
    DefaultTerminal, Frame, layout::{Constraint::{Fill, Length}, Layout}, text::Line, widgets::Paragraph
};

use crate::error::Error;
use crate::ui::area::*;

#[derive(Debug, Default)]
pub struct App {
    /// Is the application running?
    running: bool,
    // Event stream.
    event_stream: EventStream,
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

    fn draw(&mut self, frame: &mut Frame) {
        let vertical = Layout::vertical([
            Fill(1),
            Length(10),
            Length(1)
        ]);

        let [graph_area, control_area, footer_area] = vertical.areas(frame.area());

        graph::render(frame, graph_area);
        control::render(frame, control_area);
        footer::render(frame, footer_area);
        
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
            (_, KeyCode::Esc | KeyCode::Char('q'))
            | (KeyModifiers::CONTROL, KeyCode::Char('c') | KeyCode::Char('C')) => self.quit(),
            // Add other key handlers here.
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