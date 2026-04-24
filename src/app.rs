use std::{io, time::Duration};

use anyhow::Result;
use crossterm::{
    event::{self, Event, KeyCode, KeyEvent, KeyEventKind},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{
    Frame, Terminal,
    backend::CrosstermBackend,
    layout::{Alignment, Constraint, Direction, Layout},
    style::Style,
    text::{Line, Span, Text},
    widgets::{Block, Borders, Paragraph},
};

use crate::game::GameplaySnapshot;
use crate::lobby::LobbyState;

type ClientTerminal = Terminal<CrosstermBackend<io::Stdout>>;

pub fn run() -> Result<()> {
    let mut terminal = TerminalSession::enter()?;
    let mut app = ClientApp::new();
    app.run(terminal.terminal_mut())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Lobby,
    Gameplay,
}

struct ClientApp {
    page: Page,
    lobby: LobbyState,
    should_quit: bool,
}

impl ClientApp {
    fn new() -> Self {
        Self {
            page: Page::Lobby,
            lobby: LobbyState::new(),
            should_quit: false,
        }
    }

    fn run(&mut self, terminal: &mut ClientTerminal) -> Result<()> {
        while !self.should_quit {
            self.lobby.tick();
            terminal.draw(|frame| self.draw(frame))?;

            if event::poll(Duration::from_millis(33))? {
                let Event::Key(key) = event::read()? else {
                    continue;
                };
                self.handle_key(key);
            }
        }

        Ok(())
    }

    fn draw(&mut self, frame: &mut Frame<'_>) {
        match self.page {
            Page::Gameplay => self.draw_gameplay(frame),
            Page::Lobby => self.draw_lobby(frame),
        }
    }

    fn draw_gameplay(&mut self, frame: &mut Frame<'_>) {
        let area = frame.area();
        let side_panel_width = side_panel_width(area.width);
        let layout = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Min(40), Constraint::Length(side_panel_width)])
            .split(area);

        let side_panel = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(12), Constraint::Min(8)])
            .split(layout[1]);

        let snapshot = self.lobby.gameplay_snapshot(layout[0]);

        frame.render_widget(render_map(&snapshot), layout[0]);
        frame.render_widget(render_menu(&snapshot), side_panel[0]);
        frame.render_widget(render_chat(&snapshot), side_panel[1]);
    }

    fn draw_lobby(&mut self, frame: &mut Frame<'_>) {
        let copy = self
            .lobby
            .lines()
            .into_iter()
            .map(Line::from)
            .collect::<Vec<_>>();

        let widget = Paragraph::new(copy)
            .block(Block::default().borders(Borders::ALL).title("Lobby"))
            .alignment(Alignment::Left);

        frame.render_widget(widget, frame.area());
    }

    fn handle_key(&mut self, key: KeyEvent) {
        if key.kind == KeyEventKind::Release {
            return;
        }

        if self.page == Page::Lobby && self.lobby.is_editing() {
            self.lobby.handle_key(key);
            return;
        }

        match key.code {
            KeyCode::Char('q') => self.should_quit = true,
            KeyCode::Char('g') if self.page == Page::Lobby && self.lobby.can_enter_match() => {
                self.page = Page::Gameplay;
            }
            KeyCode::Tab if self.page == Page::Lobby && self.lobby.can_enter_match() => {
                self.page = Page::Gameplay;
            }
            KeyCode::Char('g') if self.page == Page::Lobby => {
                self.lobby
                    .set_message("Match has not started yet. Create or join a ready lobby first.");
            }
            KeyCode::Tab if self.page == Page::Lobby => {
                self.lobby
                    .set_message("Match has not started yet. Create or join a ready lobby first.");
            }
            KeyCode::Tab if self.page == Page::Gameplay => self.page = Page::Lobby,
            _ if self.page == Page::Lobby => {
                self.lobby.handle_key(key);
            }
            _ => self.lobby.handle_gameplay_key(key),
        }
    }
}

fn render_map(snapshot: &GameplaySnapshot) -> Paragraph<'static> {
    let lines = snapshot
        .map_rows
        .iter()
        .map(|row| {
            let spans = row
                .iter()
                .map(|cell| {
                    Span::styled(
                        cell.ch.to_string(),
                        Style::default().fg(cell.fg).bg(cell.bg),
                    )
                })
                .collect::<Vec<_>>();
            Line::from(spans)
        })
        .collect::<Vec<_>>();

    Paragraph::new(Text::from(lines)).block(
        Block::default()
            .borders(Borders::ALL)
            .title(snapshot.title.clone()),
    )
}

fn render_menu(snapshot: &GameplaySnapshot) -> Paragraph<'static> {
    Paragraph::new(snapshot.panel_lines.join("\n")).block(
        Block::default()
            .borders(Borders::ALL)
            .title(snapshot.panel_title.clone()),
    )
}

fn render_chat(snapshot: &GameplaySnapshot) -> Paragraph<'static> {
    Paragraph::new(snapshot.chat_lines.join("\n"))
        .block(Block::default().borders(Borders::ALL).title("Chat"))
}

fn side_panel_width(total_width: u16) -> u16 {
    if total_width < 86 { 28 } else { 32 }
}

struct TerminalSession {
    terminal: ClientTerminal,
}

impl TerminalSession {
    fn enter() -> Result<Self> {
        enable_raw_mode()?;

        let mut stdout = io::stdout();
        execute!(stdout, EnterAlternateScreen)?;

        let backend = CrosstermBackend::new(stdout);
        let mut terminal = Terminal::new(backend)?;
        terminal.hide_cursor()?;
        terminal.clear()?;

        Ok(Self { terminal })
    }

    fn terminal_mut(&mut self) -> &mut ClientTerminal {
        &mut self.terminal
    }
}

impl Drop for TerminalSession {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(self.terminal.backend_mut(), LeaveAlternateScreen);
        let _ = self.terminal.show_cursor();
    }
}
