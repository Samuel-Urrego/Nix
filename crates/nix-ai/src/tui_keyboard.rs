use std::io::{self, Write};

use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use crossterm::terminal::{disable_raw_mode, enable_raw_mode};

use crate::tui_screen::{
    build_frame, frame_width, layout_screen, scroll_to_show, terminal_columns, wrap_line,
    LayoutOptions, Screen,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecodedKey {
    Up,
    Down,
    PgUp,
    PgDn,
    Home,
    End,
    Enter,
    Escape,
    Space,
    Backspace,
    Interrupt,
    Text(char),
}

fn read_key() -> Option<DecodedKey> {
    loop {
        let event = event::read().ok()?;
        match event {
            Event::Key(KeyEvent {
                code,
                modifiers,
                kind,
                ..
            }) => {
                if kind == KeyEventKind::Release {
                    continue;
                }
                if modifiers.contains(KeyModifiers::CONTROL) && matches!(code, KeyCode::Char('c')) {
                    return Some(DecodedKey::Interrupt);
                }
                let key = match code {
                    KeyCode::Up => DecodedKey::Up,
                    KeyCode::Down => DecodedKey::Down,
                    KeyCode::PageUp => DecodedKey::PgUp,
                    KeyCode::PageDown => DecodedKey::PgDn,
                    KeyCode::Home => DecodedKey::Home,
                    KeyCode::End => DecodedKey::End,
                    KeyCode::Enter => DecodedKey::Enter,
                    KeyCode::Esc => DecodedKey::Escape,
                    KeyCode::Backspace => DecodedKey::Backspace,
                    KeyCode::Char(' ') => DecodedKey::Space,
                    KeyCode::Char(value) => DecodedKey::Text(value),
                    _ => continue,
                };
                return Some(key);
            }
            Event::Resize(_, _) => return Some(DecodedKey::Text('\0')),
            _ => {}
        }
    }
}

fn paint_view(
    screen: &mut Screen,
    title: &str,
    lines: &[String],
    scroll: usize,
    footer: &str,
) -> usize {
    let layout = layout_screen(&LayoutOptions {
        title,
        lines,
        scroll,
        columns: screen.columns(),
        rows: screen.rows(),
        footer,
    });
    screen.paint(&layout.lines);
    layout.scroll
}

fn hide_cursor() {
    let mut stdout = io::stdout();
    let _ = write!(stdout, "\u{1b}[?25l");
    let _ = stdout.flush();
}

fn show_cursor() {
    let mut stdout = io::stdout();
    let _ = write!(stdout, "\u{1b}[?25h");
    let _ = stdout.flush();
}

struct RawGuard {
    was_raw: bool,
    active: bool,
}

impl RawGuard {
    fn enter() -> Self {
        let was_raw = crossterm::terminal::is_raw_mode_enabled().unwrap_or(false);
        let active = enable_raw_mode().is_ok();
        Self { was_raw, active }
    }
}

impl Drop for RawGuard {
    fn drop(&mut self) {
        if self.active {
            if self.was_raw {
                let _ = enable_raw_mode();
            } else {
                let _ = disable_raw_mode();
            }
        }
        show_cursor();
    }
}

pub fn select_with_keyboard(
    screen: &mut Screen,
    prompt: &str,
    choices: &[String],
    title: &str,
    banner: Option<&[String]>,
    initial_index: i64,
) -> io::Result<i64> {
    if choices.is_empty() {
        return Ok(-1);
    }
    let _guard = RawGuard::enter();
    screen.open();
    let runtime_inner = frame_width(screen.columns()).saturating_sub(4);
    let footer = "↑↓ Navigate · Enter Select · Esc Back";
    let mut selected: usize = if initial_index >= 0 && (initial_index as usize) < choices.len() {
        initial_index as usize
    } else {
        0
    };
    let mut scroll = 0usize;
    hide_cursor();

    let body = |selected: usize| -> (Vec<String>, usize, usize) {
        let mut lines: Vec<String> = Vec::new();
        if let Some(banner) = banner {
            lines.extend(banner.iter().cloned());
            if !banner.is_empty() {
                lines.push(String::new());
            }
        }
        lines.push(prompt.to_string());
        lines.push(String::new());
        let mut starts = Vec::new();
        let mut ends = Vec::new();
        for (index, choice) in choices.iter().enumerate() {
            let text = format!("{} {choice}", if index == selected { "›" } else { " " });
            starts.push(lines.len());
            let wrapped = wrap_line(&text, runtime_inner);
            lines.extend(wrapped);
            ends.push(lines.len());
        }
        let start = starts.get(selected).copied().unwrap_or(0);
        let height = ends
            .get(selected)
            .copied()
            .map(|end| end.saturating_sub(start).max(1))
            .unwrap_or(1);
        (lines, start, height)
    };

    let mut render = |selected: usize, scroll: &mut usize| {
        let (lines, start, height) = body(selected);
        *scroll = scroll_to_show(
            start,
            height,
            *scroll,
            screen.rows().saturating_sub(3).max(1),
        );
        *scroll = paint_view(screen, title, &lines, *scroll, footer);
    };

    loop {
        render(selected, &mut scroll);
        let Some(key) = read_key() else {
            return Ok(-1);
        };
        match key {
            DecodedKey::Interrupt | DecodedKey::Escape => return Ok(-1),
            DecodedKey::Up => {
                selected = (selected + choices.len() - 1) % choices.len();
            }
            DecodedKey::Down => {
                selected = (selected + 1) % choices.len();
            }
            DecodedKey::Home => selected = 0,
            DecodedKey::End => selected = choices.len() - 1,
            DecodedKey::Enter => return Ok(selected as i64),
            DecodedKey::Text('q') | DecodedKey::Text('Q') => return Ok(-1),
            _ => {}
        }
    }
}

pub fn multi_select_with_keyboard(
    screen: &mut Screen,
    prompt: &str,
    choices: &[String],
    title: &str,
    initial_selected: &[usize],
) -> io::Result<Option<Vec<usize>>> {
    if choices.is_empty() {
        return Ok(Some(Vec::new()));
    }
    let _guard = RawGuard::enter();
    screen.open();
    let runtime_inner = frame_width(screen.columns()).saturating_sub(4);
    let footer = "↑↓ Move · Space Toggle · a All · Enter Next · Esc Back";
    let mut checked: std::collections::BTreeSet<usize> = initial_selected
        .iter()
        .copied()
        .filter(|index| *index < choices.len())
        .collect();
    let mut cursor = 0usize;
    let mut filter = String::new();
    let mut scroll = 0usize;
    hide_cursor();

    let visible = |filter: &str| -> Vec<usize> {
        let needle = filter.to_lowercase();
        choices
            .iter()
            .enumerate()
            .filter(|(_, label)| needle.is_empty() || label.to_lowercase().contains(&needle))
            .map(|(index, _)| index)
            .collect()
    };

    loop {
        let rows = visible(&filter);
        if cursor > rows.len() {
            cursor = rows.len();
        }
        let mut lines: Vec<String> = vec![
            prompt.to_string(),
            String::new(),
            format!(
                "Search: {}",
                if filter.is_empty() {
                    "type to filter"
                } else {
                    &filter
                }
            ),
            String::new(),
        ];
        if rows.is_empty() {
            lines.push("  No match for this search.".to_string());
        }
        let mut starts = Vec::new();
        let mut ends = Vec::new();
        for (position, choice_index) in rows.iter().enumerate() {
            let marker = if position == cursor { "›" } else { " " };
            let box_mark = if checked.contains(choice_index) {
                "x"
            } else {
                " "
            };
            let text = format!("{marker} [{box_mark}] {}", choices[*choice_index]);
            starts.push(lines.len());
            let wrapped = wrap_line(&text, runtime_inner);
            lines.extend(wrapped);
            ends.push(lines.len());
        }
        lines.push(String::new());
        lines.push(format!(
            "{} Next →  ({}/{} selected)",
            if cursor == rows.len() { "›" } else { " " },
            checked.len(),
            choices.len()
        ));
        let next_start = lines.len().saturating_sub(1);
        let start = if cursor == rows.len() {
            next_start
        } else {
            starts.get(cursor).copied().unwrap_or(0)
        };
        let height = if cursor == rows.len() {
            1
        } else {
            ends.get(cursor)
                .copied()
                .map(|end| end.saturating_sub(start).max(1))
                .unwrap_or(1)
        };
        scroll = scroll_to_show(
            start,
            height,
            scroll,
            screen.rows().saturating_sub(3).max(1),
        );
        scroll = paint_view(screen, title, &lines, scroll, footer);

        let Some(key) = read_key() else {
            return Ok(None);
        };
        let limit = rows.len();
        match key {
            DecodedKey::Interrupt | DecodedKey::Escape => return Ok(None),
            DecodedKey::Up => cursor = if cursor == 0 { limit } else { cursor - 1 },
            DecodedKey::Down => cursor = if cursor >= limit { 0 } else { cursor + 1 },
            DecodedKey::PgUp | DecodedKey::Home => cursor = 0,
            DecodedKey::PgDn | DecodedKey::End => cursor = limit,
            DecodedKey::Enter => {
                return Ok(Some(checked.into_iter().collect()));
            }
            DecodedKey::Backspace => {
                filter.pop();
            }
            DecodedKey::Space => {
                if let Some(choice_index) = rows.get(cursor) {
                    if checked.contains(choice_index) {
                        checked.remove(choice_index);
                    } else {
                        checked.insert(*choice_index);
                    }
                }
            }
            DecodedKey::Text('a') => {
                let all_checked = !rows.is_empty()
                    && rows
                        .iter()
                        .all(|choice_index| checked.contains(choice_index));
                for choice_index in &rows {
                    if all_checked {
                        checked.remove(choice_index);
                    } else {
                        checked.insert(*choice_index);
                    }
                }
            }
            DecodedKey::Text(ch) if ch >= ' ' => filter.push(ch),
            _ => {}
        }
    }
}

pub fn view_with_keyboard(
    screen: &mut Screen,
    title: &str,
    lines: &[String],
    footer: &str,
) -> io::Result<()> {
    let _guard = RawGuard::enter();
    screen.open();
    let body_rows = screen.rows().saturating_sub(3).max(1);
    let mut scroll = 0usize;
    hide_cursor();
    loop {
        scroll = paint_view(screen, title, lines, scroll, footer);
        let Some(key) = read_key() else {
            return Ok(());
        };
        match key {
            DecodedKey::Enter | DecodedKey::Escape | DecodedKey::Interrupt => return Ok(()),
            DecodedKey::Up => scroll = scroll.saturating_sub(1),
            DecodedKey::Down => scroll += 1,
            DecodedKey::PgUp => scroll = scroll.saturating_sub(body_rows),
            DecodedKey::PgDn => scroll += body_rows,
            DecodedKey::Home => scroll = 0,
            DecodedKey::End => scroll = usize::MAX / 2,
            _ => continue,
        }
    }
}

pub fn wait_for_keyboard() {
    let _guard = RawGuard::enter();
    loop {
        match read_key() {
            Some(DecodedKey::Enter)
            | Some(DecodedKey::Escape)
            | Some(DecodedKey::Interrupt)
            | None => return,
            _ => {}
        }
    }
}

pub trait ProgressReporter {
    /// Renders the bar for a step that is about to run.
    fn update(&mut self, completed: usize, label: &str);
    /// Replaces the bar with the final report, optionally under a new title.
    fn finish(&mut self, lines: &[String], title: Option<&str>);
}

/// Legacy in-place writer for runs that render to a plain stream.
struct InPlaceScreen {
    rows: usize,
    started: bool,
}

impl InPlaceScreen {
    fn new() -> Self {
        Self {
            rows: 0,
            started: false,
        }
    }

    fn draw(&mut self, lines: &[String]) {
        let mut stdout = io::stdout();
        if !self.started {
            let _ = writeln!(stdout, "{}", lines.join("\n"));
            let _ = stdout.flush();
            self.started = true;
            self.rows = lines.len();
            return;
        }
        let height = self.rows.max(lines.len());
        let _ = write!(stdout, "\u{1b}[{}A", self.rows);
        for index in 0..height {
            let _ = writeln!(
                stdout,
                "\u{1b}[2K{}",
                lines.get(index).map(String::as_str).unwrap_or("")
            );
        }
        let extra = height.saturating_sub(lines.len());
        if extra > 0 {
            let _ = write!(stdout, "\u{1b}[{extra}A");
        }
        let _ = stdout.flush();
        self.rows = lines.len();
    }
}

/// Framed progress bar: full-screen when a shared viewport is provided.
pub struct Progress<'a> {
    title: String,
    steps: usize,
    bar_width: usize,
    legacy: Option<InPlaceScreen>,
    screen: Option<&'a mut Screen>,
}

impl<'a> Progress<'a> {
    pub fn new(title: &str, total: usize, screen: Option<&'a mut Screen>) -> Self {
        let steps = total.max(1);
        let runtime_inner = screen
            .as_ref()
            .map(|screen| frame_width(screen.columns()).saturating_sub(4));
        let bar_width = match runtime_inner {
            Some(inner) => 10.max(28.min(inner.saturating_sub(6))),
            None => 10.max(
                28.min(
                    frame_width(terminal_columns())
                        .saturating_sub(4)
                        .saturating_sub(6),
                ),
            ),
        };
        let legacy = if runtime_inner.is_some() {
            None
        } else {
            Some(InPlaceScreen::new())
        };
        Self {
            title: title.to_string(),
            steps,
            bar_width,
            legacy,
            screen,
        }
    }

    fn draw(&mut self, content: &[String], frame_title: &str, footer: &str) {
        if let Some(screen) = self.screen.as_deref_mut() {
            let layout = layout_screen(&LayoutOptions {
                title: frame_title,
                lines: content,
                scroll: 0,
                columns: screen.columns(),
                rows: screen.rows(),
                footer,
            });
            screen.paint(&layout.lines);
            return;
        }
        if let Some(legacy) = self.legacy.as_mut() {
            legacy.draw(&build_frame(frame_title, content, 80));
        }
    }
}

impl ProgressReporter for Progress<'_> {
    fn update(&mut self, completed: usize, label: &str) {
        let bounded = completed.min(self.steps);
        let filled =
            ((self.bar_width as f64 * bounded as f64) / self.steps as f64).round() as usize;
        let bar = format!(
            "{}{}",
            "█".repeat(filled.min(self.bar_width)),
            "░".repeat(self.bar_width.saturating_sub(filled))
        );
        let percent = ((100 * bounded) as f64 / self.steps as f64).round() as i64;
        let content = vec![
            bar,
            format!("{bounded}/{} steps · {percent}%", self.steps),
            String::new(),
            label.to_string(),
        ];
        self.draw(&content, &self.title.clone(), "Installing — please wait");
    }

    fn finish(&mut self, lines: &[String], title: Option<&str>) {
        let frame_title = title.unwrap_or(&self.title).to_string();
        self.draw(lines, &frame_title, "Press Enter to continue");
    }
}

pub fn create_progress_legacy(title: &str, total: usize) -> Progress<'static> {
    Progress::new(title, total, None)
}
