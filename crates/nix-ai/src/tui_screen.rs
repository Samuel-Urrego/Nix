use std::io::{self, Write};

const MIN_COLUMNS: usize = 24;
const MIN_ROWS: usize = 8;
const MAX_FRAME_WIDTH: usize = 96;

pub fn terminal_columns() -> usize {
    crossterm::terminal::size()
        .map(|(columns, _)| columns as usize)
        .unwrap_or(80)
}

pub fn terminal_rows() -> usize {
    crossterm::terminal::size()
        .map(|(_, rows)| rows as usize)
        .unwrap_or(24)
}

pub fn char_count(value: &str) -> usize {
    value.chars().count()
}

pub fn pad_end(value: &str, width: usize) -> String {
    let count = char_count(value);
    if count >= width {
        value.to_string()
    } else {
        format!("{value}{}", " ".repeat(width - count))
    }
}

pub fn truncate_chars(value: &str, width: usize) -> String {
    value.chars().take(width).collect()
}

/// Splits a line so no rendered row ever exceeds the frame's inner width.
pub fn wrap_line(line: &str, width: usize) -> Vec<String> {
    if width == 0 {
        return vec![String::new()];
    }
    let chars: Vec<char> = line.chars().collect();
    if chars.len() <= width {
        return vec![line.to_string()];
    }
    let mut wrapped = Vec::new();
    let mut remaining = line.to_string();
    while char_count(&remaining) > width {
        let current: Vec<char> = remaining.chars().collect();
        let slice: String = current.iter().take(width).collect();
        let mut split_at = slice
            .rfind(' ')
            .map(|index| char_count(&slice[..index]))
            .unwrap_or(0);
        if split_at < 1 {
            split_at = width;
        }
        let split_chars = split_at.min(current.len());
        wrapped.push(current[..split_chars].iter().collect());
        remaining = current[split_chars..]
            .iter()
            .collect::<String>()
            .trim_start()
            .to_string();
    }
    wrapped.push(remaining);
    wrapped
}

/// Builds the exact physical rows of a frame. One column always stays free so
/// a row as wide as the terminal never auto-wraps into an extra physical row.
pub fn build_frame(title: &str, lines: &[String], columns: usize) -> Vec<String> {
    let width = 4.max(76.min(columns.saturating_sub(1)));
    let inner_width = width.saturating_sub(4);
    let wrapped: Vec<String> = lines
        .iter()
        .flat_map(|line| wrap_line(line, inner_width))
        .collect();
    let visible_title = truncate_chars(title, width.saturating_sub(4));
    let top_label = if visible_title.is_empty() {
        String::new()
    } else {
        format!(" {visible_title} ")
    };
    let top_fill = width.saturating_sub(char_count(&top_label) + 2);
    let mut rows = vec![format!("╭{top_label}{}╮", "─".repeat(top_fill))];
    for line in wrapped {
        rows.push(format!("│ {} │", pad_end(&line, inner_width)));
    }
    rows.push(format!("╰{}╯", "─".repeat(width.saturating_sub(2))));
    rows
}

pub fn write_frame(title: &str, lines: &[String], columns: usize) {
    for row in build_frame(title, lines, columns) {
        println!("{row}");
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenLayout {
    pub lines: Vec<String>,
    pub total: usize,
    pub body_rows: usize,
    pub inner_width: usize,
    pub scroll: usize,
}

pub fn frame_width(columns: usize) -> usize {
    4.max(MAX_FRAME_WIDTH.min(columns))
}

pub struct LayoutOptions<'a> {
    pub title: &'a str,
    pub lines: &'a [String],
    pub scroll: usize,
    pub columns: usize,
    pub rows: usize,
    pub footer: &'a str,
}

pub fn layout_screen(options: &LayoutOptions<'_>) -> ScreenLayout {
    let width = frame_width(options.columns);
    let inner_width = width.saturating_sub(4);
    let wrapped: Vec<String> = options
        .lines
        .iter()
        .flat_map(|line| wrap_line(line, inner_width))
        .collect();
    let body_rows = options.rows.saturating_sub(3).max(1);
    let max_scroll = wrapped.len().saturating_sub(body_rows);
    let scroll = options.scroll.min(max_scroll);
    let visible = &wrapped[scroll.min(wrapped.len())..(scroll + body_rows).min(wrapped.len())];
    let visible_title = truncate_chars(options.title, width.saturating_sub(4));
    let top_label = if visible_title.is_empty() {
        String::new()
    } else {
        format!(" {visible_title} ")
    };
    let top_fill = width.saturating_sub(char_count(&top_label) + 2);
    let mut lines = vec![format!("╭{top_label}{}╮", "─".repeat(top_fill))];
    for index in 0..body_rows {
        let line = visible.get(index).map(String::as_str).unwrap_or("");
        lines.push(format!("│ {} │", pad_end(line, inner_width)));
    }
    lines.push(format!("╰{}╯", "─".repeat(width.saturating_sub(2))));
    lines.push(truncate_chars(
        options.footer,
        options.columns.saturating_sub(1),
    ));
    ScreenLayout {
        lines,
        total: wrapped.len(),
        body_rows,
        inner_width,
        scroll,
    }
}

/// Scrolls just far enough to keep `[start, start + height)` inside the window.
pub fn scroll_to_show(start: usize, height: usize, current: usize, body_rows: usize) -> usize {
    if start < current {
        return start;
    }
    if start + height > current + body_rows {
        return (start + height).saturating_sub(body_rows);
    }
    current
}

/// Full-screen viewport on the alternate buffer.
pub struct Screen {
    opened: bool,
    last_lines: Vec<String>,
}

impl Default for Screen {
    fn default() -> Self {
        Self::new()
    }
}

impl Screen {
    pub fn new() -> Self {
        Self {
            opened: false,
            last_lines: Vec::new(),
        }
    }

    pub fn columns(&self) -> usize {
        MIN_COLUMNS.max(terminal_columns().saturating_sub(1))
    }

    pub fn rows(&self) -> usize {
        MIN_ROWS.max(terminal_rows())
    }

    pub fn is_open(&self) -> bool {
        self.opened
    }

    pub fn open(&mut self) {
        if self.opened {
            return;
        }
        self.opened = true;
        let mut stdout = io::stdout();
        let _ = write!(stdout, "\u{1b}[?1049h\u{1b}[?25l\u{1b}[2J\u{1b}[H");
        let _ = stdout.flush();
    }

    pub fn close(&mut self) {
        if !self.opened {
            return;
        }
        self.opened = false;
        let mut stdout = io::stdout();
        let _ = write!(stdout, "\u{1b}[?25h\u{1b}[?1049l");
        let _ = stdout.flush();
    }

    /// Replaces the whole viewport. Nothing is appended to the scrollback.
    pub fn paint(&mut self, lines: &[String]) {
        self.last_lines = lines.to_vec();
        let width = self.columns();
        let height = self.rows();
        let mut body = Vec::with_capacity(height);
        for index in 0..height {
            let line = lines.get(index).map(String::as_str).unwrap_or("");
            let line = truncate_chars(line, width);
            body.push(pad_end(&line, width));
        }
        let mut stdout = io::stdout();
        let _ = write!(stdout, "\u{1b}[H{}", body.join("\r\n"));
        let _ = stdout.flush();
    }

    pub fn repaint(&mut self) {
        let lines = self.last_lines.clone();
        if !lines.is_empty() {
            self.paint(&lines);
        }
    }
}
