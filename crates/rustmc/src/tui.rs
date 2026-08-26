//! Minimal ratatui TUI scaffold: event log, status bar, input line.

use std::io;

use crossterm::event::{self, Event as CEvent, KeyCode, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::backend::CrosstermBackend;
use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::widgets::{Block, Borders, List, ListItem, Paragraph};
use ratatui::Terminal;

/// Restores raw mode + alternate screen on drop.
struct TermGuard;

impl TermGuard {
    fn new() -> io::Result<Self> {
        enable_raw_mode()?;
        execute!(io::stdout(), EnterAlternateScreen)?;
        Ok(Self)
    }
}

impl Drop for TermGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), LeaveAlternateScreen);
    }
}

pub async fn run(cli: &crate::cli::Cli) -> io::Result<()> {
    let _guard = TermGuard::new()?;
    let mut terminal = Terminal::new(CrosstermBackend::new(io::stdout()))?;

    let mut log: Vec<String> = vec![format!(
        "connected: {}:{} user={} proto={}",
        cli.host, cli.port, cli.username, cli.protocol
    )];
    let mut input = String::new();

    // keyboard events on a blocking thread -> channel
    let (tx, mut rx) = tokio::sync::mpsc::channel::<CEvent>(64);
    tokio::task::spawn_blocking(move || loop {
        match event::read() {
            Ok(ev) => {
                if tx.blocking_send(ev).is_err() {
                    break;
                }
            }
            Err(_) => break,
        }
    });

    loop {
        terminal.draw(|f| ui(f, &log, &input, cli))?;
        tokio::select! {
            _ = tokio::signal::ctrl_c() => break,
            ev = rx.recv() => match ev {
                Some(CEvent::Key(k)) if k.kind == KeyEventKind::Press => match k.code {
                    KeyCode::Char('q') => break,
                    KeyCode::Enter => {
                        log.push(format!("stub: {input}"));
                        input.clear();
                    }
                    KeyCode::Char(c) => input.push(c),
                    KeyCode::Backspace => { input.pop(); }
                    _ => {}
                },
                _ => {}
            }
        }
        if log.len() > 500 {
            log.drain(..log.len() - 500);
        }
    }
    Ok(())
}

fn ui(f: &mut ratatui::Frame<'_>, log: &[String], input: &str, cli: &crate::cli::Cli) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(3), Constraint::Length(3)])
        .split(f.area());

    f.render_widget(
        Paragraph::new(format!(
            "{}:{}  user={}  proto={}   [q] quit",
            cli.host, cli.port, cli.username, cli.protocol
        ))
        .block(Block::default().borders(Borders::ALL).title("status")),
        chunks[0],
    );
    f.render_widget(
        List::new(log.iter().map(|l| ListItem::new(l.as_str())).collect::<Vec<_>>())
            .block(Block::default().borders(Borders::ALL).title("log")),
        chunks[1],
    );
    f.render_widget(
        Paragraph::new(input)
            .block(Block::default().borders(Borders::ALL).title("input")),
        chunks[2],
    );
}
