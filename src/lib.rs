//! Splits a SQL file into its statements, like the official client of each database.
//!
//! Splitting by `;` works until there is a trigger, a function, a `DELIMITER` or a `;` inside of a text.
//!
//! ```
//! use sqlcut::{Database, split};
//!
//! # fn main() -> Result<(), sqlcut::Error> {
//! let script = "
//! -- Orders; and their history
//! CREATE TRIGGER changed AFTER UPDATE ON orders BEGIN
//!   INSERT INTO history VALUES (new.id, CASE new.state WHEN 'paid' THEN 1 END);
//!   DELETE FROM pending WHERE id = new.id;
//! END;
//! INSERT INTO orders VALUES (1, 'new; not paid')";
//!
//! let mut lines = Vec::new();
//! for part in split(Database::Sqlite, script) {
//!     let part = part?; // For example, a text that does not end, with its line.
//!     // Here goes your client: connection.execute(part.sql(), [])?;
//!     lines.push(part.line());
//! }
//! assert_eq!(lines, [3, 7]);
//! # Ok(())
//! # }
//! ```
//!
//! It knows about quotes, comments, parentheses and blocks, and nothing else: it does not check that the SQL is
//! right. What each database does is in [`Database`].
mod scan;

use scan::{Piece, Scanner};
use std::{error, fmt, iter::FusedIterator, ops::Range};

/// Which database the file is for. Each one has its own rules for texts, comments and blocks.
///
/// The rest of the rules are the same: a `;` ends a statement if it is not inside of a text, a name or a comment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Database {
    /// PostgreSQL, like `psql`.
    ///
    /// With `$tag$…$tag$`, `E'…'`, comments inside of others, a `;` between parentheses and the functions with
    /// `BEGIN ATOMIC … END`. After `COPY … FROM stdin` it takes the rows apart: see [`Part::data`].
    Postgres,
    /// SQLite, like `sqlite3`.
    ///
    /// With `[…]`, `` `…` `` and the triggers, which end with `END;`.
    Sqlite,
    /// MySQL and MariaDB, like `mysql` and `mariadb`.
    ///
    /// With `DELIMITER`, `\` inside of texts, `# …`, and `USE name` without a `;`. Without a `DELIMITER`, a procedure
    /// or a trigger with several statements is cut, as in those clients.
    Mysql,
}

/// The statements of a file, in order, from [`split`]. After an error there are no more.
#[derive(Clone, Debug)]
pub struct Split<'a> {
    database: Database,
    scanner: Scanner<'a>,
    /// Until where the lines were counted, and how many there are.
    lines: (usize, usize),
    is_over: bool,
}

/// One statement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part<'a> {
    sql: &'a str,
    start: usize,
    line: usize,
    data: Option<&'a str>,
}

impl<'a> Part<'a> {
    /// The text as it is in the file, without the `;` or the delimiter, and without the comments before it.
    #[must_use]
    pub const fn sql(&self) -> &'a str {
        self.sql
    }

    /// The line of the file where it starts. The first one is 1.
    #[must_use]
    pub const fn line(&self) -> usize {
        self.line
    }

    /// Where it is in the file, in bytes.
    #[must_use]
    pub const fn range(&self) -> Range<usize> {
        self.start..self.start + self.sql.len()
    }

    /// The rows that come after `COPY … FROM stdin;` in PostgreSQL, up to the line with `\.`. They are not SQL: the
    /// client sends them in another way.
    #[must_use]
    pub const fn data(&self) -> Option<&'a str> {
        self.data
    }
}

/// Why the file cannot be split. Each one has the number of a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// A text, a name or a comment that starts in this line does not end.
    Unclosed(usize),
    /// An order for the client program and not for the database, such as `\connect`, `.mode` or `source`.
    ///
    /// `\restrict` and `\unrestrict`, which `pg_dump` writes, are not an error: they are left out.
    Command(usize),
    /// `DELIMITER` without a delimiter, or with a `\`.
    Delimiter(usize),
    /// There is something else in the line of a `COPY … FROM stdin;`, before its rows.
    Copy(usize),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unclosed(line) => write!(
                f,
                "line {line}: a text, a name or a comment starts here and does not end"
            ),
            Self::Command(line) => write!(
                f,
                "line {line}: this is for the client program, and not SQL"
            ),
            Self::Delimiter(line) => write!(f, "line {line}: the delimiter is not valid"),
            Self::Copy(line) => write!(
                f,
                "line {line}: there is something else in the line of the COPY"
            ),
        }
    }
}

impl error::Error for Error {}

/// Splits a file into its statements.
///
/// Nothing is copied. What only has spaces and comments does not come out, and the last statement does not need a
/// `;`. It does not check that the SQL is right.
#[must_use]
pub fn split(database: Database, sql: &str) -> Split<'_> {
    // Some editors write this mark at the start of a file.
    let at = if sql.starts_with('\u{feff}') {
        '\u{feff}'.len_utf8()
    } else {
        0
    };
    Split {
        database,
        scanner: Scanner::new(database, sql, at),
        lines: (0, 1),
        is_over: false,
    }
}

/// What the client of MySQL and MariaDB takes as an order for itself, and is not SQL. `DELIMITER` and `USE` go apart.
const ORDERS: [&str; 24] = [
    "charset",
    "clear",
    "connect",
    "costs",
    "edit",
    "ego",
    "exit",
    "go",
    "nopager",
    "notee",
    "nowarning",
    "pager",
    "print",
    "prompt",
    "query_attributes",
    "quit",
    "rehash",
    "resetconnection",
    "sandbox",
    "source",
    "status",
    "system",
    "tee",
    "warnings",
];

impl<'a> Iterator for Split<'a> {
    type Item = Result<Part<'a>, Error>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.is_over {
            return None;
        }
        let part = self.part().transpose();
        self.is_over = !matches!(part, Some(Ok(_)));
        part
    }
}

impl FusedIterator for Split<'_> {}

impl<'a> Split<'a> {
    fn part(&mut self) -> Result<Option<Part<'a>>, Error> {
        // What is before the statement.
        let (start, first) = loop {
            let start = self.scanner.at;
            match self.piece(true)? {
                Piece::Blank | Piece::End => {}
                Piece::Eof => return Ok(None),
                Piece::Command => {
                    let is_known =
                        ["\\restrict", "\\unrestrict"].contains(&self.scanner.word_from(start));
                    if !is_known {
                        return Err(Error::Command(self.line(start)));
                    }
                    self.scanner.skip_line();
                }
                Piece::Word(word) if ORDERS.iter().any(|order| self.is_order(word, order)) => {
                    return Err(Error::Command(self.line(start)));
                }
                Piece::Word(word) if self.is_order(word, "delimiter") => {
                    if !self.scanner.set_delimiter() {
                        return Err(Error::Delimiter(self.line(start)));
                    }
                }
                piece => break (start, piece),
            }
        };

        // MySQL and MariaDB take `USE name` up to the end of the line.
        let is_use = matches!(first, Piece::Word(word) if self.is_order(word, "use"));
        let mut block = Block::default();
        let mut piece = first;
        let end = loop {
            block.add(self.database, &piece);
            let end = self.scanner.at;
            if is_use && self.scanner.is_at_line_end() {
                break end;
            }
            piece = self.piece(false)?;
            match piece {
                Piece::End if !block.is_open(self.database) => break end,
                Piece::Eof => break end,
                Piece::Command => return Err(Error::Command(self.line(end))),
                _ => {}
            }
        };
        let is_copy =
            matches!(piece, Piece::End) && self.database == Database::Postgres && block.is_copy();
        let data = if is_copy {
            Some(
                self.scanner
                    .rows()
                    .ok_or_else(|| Error::Copy(self.line(end)))?,
            )
        } else {
            None
        };
        let sql = self.scanner.text[start..end].trim_ascii_end();
        Ok(Some(Part {
            sql,
            start,
            line: self.line(start),
            data,
        }))
    }

    fn piece(&mut self, is_first: bool) -> Result<Piece<'a>, Error> {
        let start = self.scanner.at;
        self.scanner
            .piece(is_first)
            .ok_or_else(|| Error::Unclosed(self.line(start)))
    }

    /// Only the lines after the last ones are counted, because the positions never go back.
    fn line(&mut self, position: usize) -> usize {
        let (counted, line) = self.lines;
        let more = self.scanner.text[counted..position].matches('\n').count();
        self.lines = (position, line + more);
        line + more
    }

    /// The client of MySQL and MariaDB has some orders without a `\`.
    fn is_order(&self, word: &str, order: &str) -> bool {
        self.database == Database::Mysql && is(word, order)
    }
}

/// What a statement has up to now, to know if a `;` ends it.
#[derive(Default)]
struct Block<'a> {
    /// The first words. As in `psql`, numbers, texts and signs do not count.
    words: [&'a str; 4],
    count: usize,
    parentheses: usize,
    /// How many `BEGIN` and `CASE` are open, in PostgreSQL.
    begins: usize,
    /// The last word, or an empty one, and the one before.
    last: [&'a str; 2],
    has_rows: bool,
    trigger: Trigger,
}

/// If a statement is `[EXPLAIN [QUERY PLAN]] CREATE [TEMP] TRIGGER`.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Trigger {
    #[default]
    Start,
    Explain,
    Create,
    Yes,
    No,
}

impl Trigger {
    /// Between `EXPLAIN` and `CREATE` there can be other words, as in SQLite.
    fn next(self, word: &str) -> Self {
        let is_one = |words: &[&str]| words.iter().any(|other| is(word, other));
        match self {
            Self::Start if is(word, "explain") => Self::Explain,
            Self::Start | Self::Explain if is(word, "create") => Self::Create,
            Self::Explain if !is_one(&["explain", "temp", "temporary", "trigger", "end"]) => {
                Self::Explain
            }
            Self::Create if is_one(&["temp", "temporary"]) => Self::Create,
            Self::Create if is(word, "trigger") => Self::Yes,
            Self::Yes => Self::Yes,
            _ => Self::No,
        }
    }
}

impl<'a> Block<'a> {
    fn add(&mut self, database: Database, piece: &Piece<'a>) {
        let word = match piece {
            Piece::Blank => return,
            Piece::Word(word) => *word,
            Piece::End => ";",
            _ => "",
        };
        if matches!(piece, Piece::Word(_))
            && !word.starts_with(|first: char| first.is_ascii_digit())
            && let Some(place) = self.words.get_mut(self.count)
        {
            *place = word;
            self.count += 1;
        }
        self.last = [self.last[1], word];
        self.trigger = self.trigger.next(word);
        match piece {
            Piece::Open => self.parentheses += 1,
            Piece::Close => self.parentheses = self.parentheses.saturating_sub(1),
            _ => {}
        }
        if database != Database::Postgres || self.parentheses > 0 {
            return;
        }
        self.has_rows |= is(self.last[0], "from") && is(word, "stdin");
        if self.is_routine() {
            if is(word, "begin") || (is(word, "case") && self.begins > 0) {
                self.begins += 1;
            } else if is(word, "end") {
                self.begins = self.begins.saturating_sub(1);
            }
        }
    }

    /// If the `;` that was just found is inside of something.
    fn is_open(&self, database: Database) -> bool {
        match database {
            Database::Postgres => self.parentheses > 0 || self.begins > 0,
            // It ends with `; END ;`.
            Database::Sqlite => {
                self.trigger == Trigger::Yes && !(is(self.last[1], "end") && self.last[0] == ";")
            }
            Database::Mysql => false,
        }
    }

    /// `CREATE [OR REPLACE] FUNCTION` or `PROCEDURE`, where the body can go without quotes.
    fn is_routine(&self) -> bool {
        let [first, second, third, fourth] = self.words;
        let kind = if is(second, "or") && is(third, "replace") {
            fourth
        } else {
            second
        };
        is(first, "create") && (is(kind, "function") || is(kind, "procedure"))
    }

    fn is_copy(&self) -> bool {
        is(self.words[0], "copy") && self.has_rows
    }
}

fn is(word: &str, other: &str) -> bool {
    word.eq_ignore_ascii_case(other)
}
