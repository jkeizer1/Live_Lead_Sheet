//! Text of several lines being typed or pasted: the lines and where the
//! cursor is. A cue's notes are edited in one (`Cue_Spec.md`, section 8).

/// The lines of the text, and the cursor's line and its place in that
/// line counted in characters (not bytes).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextArea {
    lines: Vec<String>,
    cursor_line: usize,
    cursor_chars: usize,
}

impl TextArea {
    /// An area holding `text`, the cursor at its end.
    #[must_use]
    pub fn new(text: &str) -> TextArea {
        let lines: Vec<String> = if text.is_empty() {
            vec![String::new()]
        } else {
            text.split('\n').map(str::to_string).collect()
        };
        let cursor_line: usize = lines.len() - 1;
        let cursor_chars: usize = lines[cursor_line].chars().count();
        TextArea {
            lines,
            cursor_line,
            cursor_chars,
        }
    }

    /// The whole text, its lines joined by `\n`.
    #[must_use]
    pub fn text(&self) -> String {
        self.lines.join("\n")
    }

    #[must_use]
    pub fn lines(&self) -> &[String] {
        &self.lines
    }

    /// The cursor's line, and its place in the line in characters.
    #[must_use]
    pub fn cursor(&self) -> (usize, usize) {
        (self.cursor_line, self.cursor_chars)
    }

    /// The cursor line's text before the cursor, so the screen can place
    /// the cursor after it.
    #[must_use]
    pub fn text_before_cursor(&self) -> &str {
        let line: &str = &self.lines[self.cursor_line];
        &line[..byte_offset(line, self.cursor_chars)]
    }

    /// Types or pastes text at the cursor: a line break (`\n`, or `\r\n`
    /// from another program) starts a new line, a tab is four spaces, and
    /// other control characters are left out.
    pub fn insert(&mut self, typed: &str) {
        let typed: String = typed.replace("\r\n", "\n").replace('\t', "    ");
        for character in typed.chars() {
            if character == '\n' || character == '\r' {
                self.new_line();
            } else if !character.is_control() {
                let line: &mut String = &mut self.lines[self.cursor_line];
                let at: usize = byte_offset(line, self.cursor_chars);
                line.insert(at, character);
                self.cursor_chars += 1;
            }
        }
    }

    /// Enter: the line split at the cursor, the cursor at the new line's
    /// start.
    pub fn new_line(&mut self) {
        let line: &mut String = &mut self.lines[self.cursor_line];
        let at: usize = byte_offset(line, self.cursor_chars);
        let after: String = line.split_off(at);
        self.cursor_line += 1;
        self.lines.insert(self.cursor_line, after);
        self.cursor_chars = 0;
    }

    /// The character before the cursor deleted; at a line's start, the line
    /// joined to the one above.
    pub fn backspace(&mut self) {
        if self.cursor_chars > 0 {
            self.cursor_chars -= 1;
            let line: &mut String = &mut self.lines[self.cursor_line];
            let at: usize = byte_offset(line, self.cursor_chars);
            line.remove(at);
        } else if self.cursor_line > 0 {
            let line: String = self.lines.remove(self.cursor_line);
            self.cursor_line -= 1;
            self.cursor_chars = self.lines[self.cursor_line].chars().count();
            self.lines[self.cursor_line].push_str(&line);
        }
    }

    /// The character after the cursor deleted; at a line's end, the next
    /// line joined to this one.
    pub fn delete(&mut self) {
        let length: usize = self.lines[self.cursor_line].chars().count();
        if self.cursor_chars < length {
            let line: &mut String = &mut self.lines[self.cursor_line];
            let at: usize = byte_offset(line, self.cursor_chars);
            line.remove(at);
        } else if self.cursor_line + 1 < self.lines.len() {
            let next: String = self.lines.remove(self.cursor_line + 1);
            self.lines[self.cursor_line].push_str(&next);
        }
    }

    pub fn left(&mut self) {
        if self.cursor_chars > 0 {
            self.cursor_chars -= 1;
        } else if self.cursor_line > 0 {
            self.cursor_line -= 1;
            self.cursor_chars = self.lines[self.cursor_line].chars().count();
        }
    }

    pub fn right(&mut self) {
        let length: usize = self.lines[self.cursor_line].chars().count();
        if self.cursor_chars < length {
            self.cursor_chars += 1;
        } else if self.cursor_line + 1 < self.lines.len() {
            self.cursor_line += 1;
            self.cursor_chars = 0;
        }
    }

    /// The line above, at the same place or its end.
    pub fn up(&mut self) {
        if self.cursor_line > 0 {
            self.cursor_line -= 1;
            self.keep_in_line();
        }
    }

    /// The line below, at the same place or its end.
    pub fn down(&mut self) {
        if self.cursor_line + 1 < self.lines.len() {
            self.cursor_line += 1;
            self.keep_in_line();
        }
    }

    pub fn home(&mut self) {
        self.cursor_chars = 0;
    }

    pub fn end(&mut self) {
        self.cursor_chars = self.lines[self.cursor_line].chars().count();
    }

    fn keep_in_line(&mut self) {
        self.cursor_chars = self
            .cursor_chars
            .min(self.lines[self.cursor_line].chars().count());
    }
}

/// The byte offset of character `chars` in `line`, or its end.
fn byte_offset(line: &str, chars: usize) -> usize {
    line.char_indices()
        .nth(chars)
        .map_or(line.len(), |(at, _)| at)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_paste_of_several_lines_is_split_at_its_breaks() {
        let mut area: TextArea = TextArea::new("");
        area.insert("Division  Range\r\n1/12  0 – 11\n1/8\t12 – 23");
        assert_eq!(
            area.lines(),
            &["Division  Range", "1/12  0 – 11", "1/8    12 – 23"]
        );
        // "1/8", four spaces for the tab, "12 – 23": 14 characters.
        assert_eq!(area.cursor(), (2, 14));
    }

    #[test]
    fn enter_backspace_and_delete_split_and_join_lines() {
        let mut area: TextArea = TextArea::new("ab");
        area.left();
        area.new_line();
        assert_eq!(area.text(), "a\nb");
        area.backspace();
        assert_eq!(area.text(), "ab");
        assert_eq!(area.cursor(), (0, 1));
        area.new_line();
        area.up();
        area.end();
        area.delete();
        assert_eq!(area.text(), "ab");
    }

    #[test]
    fn up_and_down_keep_the_place_in_a_shorter_line() {
        let mut area: TextArea = TextArea::new("long line\nab");
        area.up();
        assert_eq!(area.cursor(), (0, 2));
        area.end();
        area.down();
        assert_eq!(area.cursor(), (1, 2));
    }
}
