//! Goes through the text piece by piece. It knows quotes, comments and words, and nothing else about SQL.

use crate::Database;

/// What there is at a position.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece<'a> {
    /// Spaces or a comment.
    Blank,
    Word(&'a str),
    Open,
    Close,
    /// The `;` or the delimiter.
    End,
    /// Something for the client program. The position does not go after it.
    Command,
    /// A text, a name between quotes, a number or a sign.
    Other,
    Eof,
}

#[derive(Clone, Debug)]
pub struct Scanner<'a> {
    pub text: &'a str,
    /// It is always between two characters.
    pub at: usize,
    database: Database,
    delimiter: &'a str,
}

/// Letters, and all that is not ASCII, as the three databases do.
const fn is_letter(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_' || !byte.is_ascii()
}

const fn is_in_word(byte: u8) -> bool {
    is_letter(byte) || byte.is_ascii_digit() || byte == b'$'
}

/// With the vertical tab, which Rust leaves out.
const fn is_space(byte: u8) -> bool {
    byte.is_ascii_whitespace() || byte == 0x0b
}

impl<'a> Scanner<'a> {
    pub const fn new(database: Database, text: &'a str, at: usize) -> Self {
        Self {
            text,
            at,
            database,
            delimiter: ";",
        }
    }

    fn rest(&self) -> &'a str {
        &self.text[self.at..]
    }

    /// The byte that is so far from here, or 0 at the end.
    fn byte(&self, far: usize) -> u8 {
        self.text
            .as_bytes()
            .get(self.at + far)
            .copied()
            .unwrap_or(0)
    }

    /// The next piece, or `None` if it does not end. `is_first` says that no statement has started.
    pub fn piece(&mut self, is_first: bool) -> Option<Piece<'a>> {
        let rest = self.rest();
        if rest.is_empty() {
            return Some(Piece::Eof);
        }
        if rest.starts_with(self.delimiter) {
            self.at += self.delimiter.len();
            return Some(Piece::End);
        }
        let byte = self.byte(0);
        if is_space(byte) {
            self.skip_while(is_space);
            return Some(Piece::Blank);
        }
        if self.is_line_comment(is_first) {
            self.at += rest.find('\n').unwrap_or(rest.len());
            return Some(Piece::Blank);
        }
        if rest.starts_with("/*") {
            return self.comment();
        }
        if byte.is_ascii_digit() || is_letter(byte) {
            return self.word();
        }
        match (byte, self.database) {
            (b'(', _) => Some(self.one(Piece::Open)),
            (b')', _) => Some(self.one(Piece::Close)),
            (b'\'', database) => self.quoted("'", database == Database::Mysql),
            (b'"', database) => self.quoted("\"", database == Database::Mysql),
            (b'`', Database::Sqlite | Database::Mysql) => self.quoted("`", false),
            (b'[', Database::Sqlite) => self.up_to("]"),
            (b'$', Database::Postgres) => self.dollars(),
            (b'\\', Database::Mysql) if matches!(self.byte(1), b'g' | b'G') => {
                self.at += 2;
                Some(Piece::End)
            }
            (b'\\', Database::Postgres | Database::Mysql) => Some(Piece::Command),
            (b'.', Database::Sqlite) if is_first => Some(Piece::Command),
            _ => Some(self.one(Piece::Other)),
        }
    }

    const fn one(&mut self, piece: Piece<'a>) -> Piece<'a> {
        self.at += 1;
        piece
    }

    fn skip_while(&mut self, is_in: impl Fn(u8) -> bool) {
        self.at += self.rest().bytes().take_while(|&byte| is_in(byte)).count();
    }

    /// Goes after the next one of these, without the first character from here.
    fn up_to(&mut self, end: &str) -> Option<Piece<'a>> {
        self.at += 1 + self.rest()[1..].find(end)? + end.len();
        Some(Piece::Other)
    }

    fn is_line_comment(&self, is_first: bool) -> bool {
        let is_dashes = self.byte(0) == b'-' && self.byte(1) == b'-';
        if self.database != Database::Mysql {
            return is_dashes;
        }
        // Here `5--1` is 6, and a comment needs a space. The client does not ask for it at the start.
        self.byte(0) == b'#' || (is_dashes && (is_first || self.byte(2) <= b' '))
    }

    /// A comment between `/*` and `*/`. In PostgreSQL there can be others inside.
    fn comment(&mut self) -> Option<Piece<'a>> {
        let rest = self.rest();
        // MySQL and MariaDB run what is inside of these, and their clients split it. But the first line of a dump of
        // MariaDB, `/*M!999999\- enable the sandbox mode */`, is only for the client.
        if self.database == Database::Mysql
            && !rest.starts_with("/*M!999999\\-")
            && (rest.starts_with("/*!") || rest.starts_with("/*M!"))
        {
            self.at += if rest.starts_with("/*!") { 3 } else { 4 };
            return Some(Piece::Other);
        }
        let mut open = 0;
        let mut place = 0;
        loop {
            let rest = &rest.as_bytes()[place..];
            if rest.starts_with(b"/*") && (open == 0 || self.database == Database::Postgres) {
                open += 1;
                place += 2;
            } else if rest.starts_with(b"*/") {
                open -= 1;
                place += 2;
                if open == 0 {
                    self.at += place;
                    return Some(Piece::Blank);
                }
            } else if rest.is_empty() {
                return None;
            } else {
                place += 1;
            }
        }
    }

    fn word(&mut self) -> Option<Piece<'a>> {
        let start = self.at;
        if self.database == Database::Mysql {
            // The delimiter can be in the middle of a word.
            while is_in_word(self.byte(0))
                && !(self.at > start && self.rest().starts_with(self.delimiter))
            {
                self.at += self.rest().chars().next().map_or(1, char::len_utf8);
            }
        } else {
            // After a number, a `$` can start a text in PostgreSQL.
            if self.database == Database::Postgres {
                self.skip_while(|byte| byte.is_ascii_digit());
            }
            if self.database == Database::Sqlite || is_letter(self.byte(0)) {
                self.skip_while(is_in_word);
            }
        }
        let word = &self.text[start..self.at];
        if self.database == Database::Postgres
            && word.eq_ignore_ascii_case("e")
            && self.byte(0) == b'\''
        {
            return self.escaped();
        }
        Some(Piece::Word(word))
    }

    /// A text or a name. The quote twice is one quote inside.
    fn quoted(&mut self, quote: &str, has_escapes: bool) -> Option<Piece<'a>> {
        loop {
            self.at += 1;
            let rest = self.rest();
            let end = rest
                .find(|letter: char| quote.contains(letter) || (has_escapes && letter == '\\'))?;
            self.at += end;
            if self.byte(0) == b'\\' {
                self.at += 1;
                // The next one goes in the text, also if it is a quote.
                self.at += self.rest().chars().next()?.len_utf8() - 1;
            } else if self.rest()[1..].starts_with(quote) {
                self.at += 1;
            } else {
                self.at += 1;
                return Some(Piece::Other);
            }
        }
    }

    /// `E'…'` in PostgreSQL. If there is another text in the next line, it is part of this one.
    fn escaped(&mut self) -> Option<Piece<'a>> {
        loop {
            self.quoted("'", true)?;
            let rest = self.rest();
            let next =
                rest.trim_start_matches(|letter: char| letter.is_ascii() && is_space(letter as u8));
            let between = &rest[..rest.len() - next.len()];
            if !next.starts_with('\'') || !between.contains(['\n', '\r']) {
                return Some(Piece::Other);
            }
            self.at += between.len();
        }
    }

    /// `$$…$$` or `$tag$…$tag$` in PostgreSQL, or only a `$`.
    fn dollars(&mut self) -> Option<Piece<'a>> {
        let rest = self.rest();
        let tag = rest[1..]
            .bytes()
            .take_while(|&byte| is_in_word(byte) && byte != b'$')
            .count();
        if self.byte(1).is_ascii_digit() || self.byte(tag + 1) != b'$' {
            return Some(self.one(Piece::Other));
        }
        let mark = &rest[..tag + 2];
        self.at += mark.len() + rest[mark.len()..].find(mark)? + mark.len();
        Some(Piece::Other)
    }

    /// What there is from a position to the next space.
    pub fn word_from(&self, start: usize) -> &'a str {
        self.text[start..]
            .split_ascii_whitespace()
            .next()
            .unwrap_or_default()
    }

    /// What is left of this line, and goes to the next one.
    pub fn skip_line(&mut self) -> &'a str {
        let rest = self.rest();
        let line = rest.find('\n').map_or(rest, |end| &rest[..=end]);
        self.at += line.len();
        line
    }

    pub fn is_at_line_end(&self) -> bool {
        matches!(self.byte(0), b'\n' | b'\r')
    }

    /// Reads what is after `DELIMITER`. It says if it is valid.
    pub fn set_delimiter(&mut self) -> bool {
        if !is_space(self.byte(0)) {
            return false;
        }
        let line = self.skip_line().trim_ascii();
        let quote = line.chars().next().filter(|first| "'\"`".contains(*first));
        self.delimiter = match quote {
            Some(quote) => line[1..].split(quote).next().unwrap_or_default(),
            None => line.split_ascii_whitespace().next().unwrap_or_default(),
        };
        !self.delimiter.is_empty() && !self.delimiter.contains('\\')
    }

    /// The rows of a `COPY`, up to `\.` or to the end. `None` if there is something else in its line.
    pub fn rows(&mut self) -> Option<&'a str> {
        if !self.skip_line().trim_ascii().is_empty() {
            return None;
        }
        let start = self.at;
        loop {
            let end = self.at;
            let line = self.skip_line();
            if line.is_empty() || line.trim_ascii_end() == "\\." {
                return Some(&self.text[start..end]);
            }
        }
    }
}
