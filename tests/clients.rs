//! Difficult texts made at random and two real dumps, against what the official clients did with them.
//!
//! In the files of `data`, `<` is a text, and each `>` a statement that arrived to the server, without its spaces and
//! without the comments before it. `!` is a comment that does not end.

use sqlcut::{Database, Error, split};

fn unescape(line: &str) -> String {
    let mut text = String::new();
    let mut letters = line.chars();
    while let Some(letter) = letters.next() {
        text.push(match letter {
            '\\' => match letters.next() {
                Some('n') => '\n',
                Some('r') => '\r',
                Some('t') => '\t',
                other => other.unwrap(),
            },
            other => other,
        });
    }
    text
}

fn without_spaces(sql: &str) -> String {
    sql.chars()
        .filter(|letter| !letter.is_ascii_whitespace() && *letter != '\u{b}')
        .collect()
}

/// The clients of MySQL and MariaDB put a comment that is after the delimiter, in the same line, with the statement. In
/// what `psql` sends at the end of a file, the last `;` can be inside of parentheses, and it is not in the data.
fn is_same(database: Database, found: &str, expected: &str) -> bool {
    match database {
        Database::Postgres => expected == found || Some(expected) == found.strip_suffix(';'),
        Database::Mysql => expected
            .strip_prefix(found)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(['#', '-'])),
        _ => expected == found,
    }
}

/// Says how many statements were the same.
fn compare(database: Database, data: &str) -> usize {
    let mut same = 0;
    let mut bad = Vec::new();
    let mut lines = data.lines().peekable();
    while let Some(line) = lines.next() {
        let text = unescape(line.strip_prefix("< ").unwrap());
        let mut expected: Vec<String> = Vec::new();
        while let Some(line) = lines.next_if(|line| line.starts_with("> ")) {
            expected.push(unescape(&line[2..]));
        }
        let is_open = lines.next_if(|line| line.starts_with('!')).is_some();
        let mut found = Vec::new();
        let mut error = None;
        for part in split(database, &text) {
            match part {
                Ok(part) => found.push(without_spaces(part.sql())),
                Err(other) => error = Some(other),
            }
        }
        // The clients send what does not end as it is, or leave it out. With an order that they do not know, they go on.
        let is_right = match error {
            None => !is_open && found.len() == expected.len(),
            Some(Error::Unclosed(_)) => {
                found.len() == expected.len() || found.len() + 1 == expected.len()
            }
            Some(Error::Command(_)) => found.len() <= expected.len(),
            Some(_) => false,
        };
        if is_right
            && found
                .iter()
                .zip(&expected)
                .all(|(found, expected)| is_same(database, found, expected))
        {
            same += found.len();
        } else {
            bad.push(format!(
                "{text:?}\nfound:    {found:?} {error:?}\nexpected: {expected:?}\n"
            ));
        }
    }
    bad.sort_by_key(String::len);
    assert!(
        bad.is_empty(),
        "{} are different:\n{}",
        bad.len(),
        bad[..bad.len().min(9)].join("\n")
    );
    same
}

#[test]
fn like_psql() {
    let same = compare(Database::Postgres, include_str!("data/postgres.txt"));
    assert!(same > 300, "{same}");
}

#[test]
fn like_sqlite() {
    let same = compare(Database::Sqlite, include_str!("data/sqlite.txt"));
    assert!(same > 300, "{same}");
}

#[test]
fn like_mariadb() {
    let same = compare(Database::Mysql, include_str!("data/mysql.txt"));
    assert!(same > 300, "{same}");
}

#[test]
fn a_dump_of_postgres() {
    assert_eq!(
        compare(Database::Postgres, include_str!("data/pg_dump.txt")),
        37
    );
}

#[test]
fn a_dump_of_mariadb() {
    assert_eq!(
        compare(Database::Mysql, include_str!("data/mariadb_dump.txt")),
        108
    );
}
