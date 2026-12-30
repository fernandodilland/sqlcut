# sqlcut

**English** · [Español](docs/README.es.md) · [Português](docs/README.pt-BR.md) · [Français](docs/README.fr.md) · [Deutsch](docs/README.de.md) · [日本語](docs/README.ja.md) · [简体中文](docs/README.zh-CN.md)

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](LICENSE)
[![crates.io version](https://img.shields.io/crates/v/sqlcut?style=social&logo=rust)](https://crates.io/crates/sqlcut)
[![crates.io downloads](https://img.shields.io/crates/d/sqlcut?style=social&logo=rust)](https://crates.io/crates/sqlcut)
[![docs.rs](https://img.shields.io/docsrs/sqlcut?style=social&logo=docsdotrs)](https://docs.rs/sqlcut)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/sqlcut/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/sqlcut/actions/workflows/ci.yml)

Splits a SQL file into its statements, like the official client of each database. For PostgreSQL, SQLite, MySQL and
MariaDB. It is independent, and it is not a part of any of them.

A tool for migrations or test data has a file, and has to send its statements one by one. Splitting by `;` works until
there is a trigger, a function, a `DELIMITER` or a `;` inside of a text.

## Usage

```sh
cargo add sqlcut
```

```rust
use sqlcut::{Database, split};

for part in split(Database::Postgres, &script) {
    let part = part?; // A text or a comment that does not end, with its line.
    connection.execute(part.sql())?; // Your client, with the text as it is in the file.
}
```

- `part.line()` and `part.range()` say where it is, to show an error.
- `part.data()` has the rows after a `COPY … FROM stdin`, which are not SQL.
- What only has spaces and comments does not come out.

This is the trigger of [list.rs](examples/list.rs), which also reads your files:

```text
line 2: CREATE TABLE orders (id INTEGER PRIMARY KEY, state TEXT) (56 bytes)
line 3: CREATE TRIGGER changed AFTER UPDATE ON orders BEGIN (174 bytes)
line 7: INSERT INTO orders VALUES (1, 'new; not paid') (46 bytes)
```

It has no dependencies, and it does not copy the text.

## What it knows

| Database | |
|---|---|
| PostgreSQL | `$$…$$`, `$tag$…$tag$`, `E'…\'…'`, comments inside of others, names with `$`, `CREATE RULE … DO (…; …)`, `BEGIN ATOMIC … END` with `CASE … END` inside, and `COPY … FROM stdin` with its rows |
| SQLite | `[a;b]`, `` `a;b` ``, `CREATE [TEMP] TRIGGER … END;`, also after `EXPLAIN` |
| MySQL and MariaDB | `DELIMITER`, `'it\'s'`, `` `a;b` ``, `# …`, `5--1` (which is not a comment), `/*! … */`, `\G`, and `USE name` without a `;` |

It was compared with the official programs, with texts made at random from difficult pieces. This is how many texts
gave the same statements:

| Program | Texts | Same |
|---|---:|---:|
| `psql` 18.6 | 4,673 | all |
| `sqlite3_complete` 3.46.1 | 100,000 | all |
| `mariadb` 11.8.6 | 1,198 | all |

A dump of `pg_dump` and one of `mariadb-dump`, with functions, triggers, events and difficult rows, also gave the same.
A part of these texts is in the tests. It was not run against the client of MySQL.

There are five differences, on purpose:

- `E'a'` with another text in the next line is only one text for PostgreSQL, and here it is never cut.
- After the rows of a `COPY`, a `;` that is alone changes nothing, and neither does a statement that has no words: what
  follows always comes out.
- `DELIMITER` also works after a `;` in the same line, and after a comment or a line that only has spaces. There,
  `mariadb` sends it to the server, which does not know it.
- In SQLite, a line that only has `/` or `go` does not end a statement. The `sqlite3` program ends it there, as if it were
  a `;`.
- An order for the client, such as `\connect`, `.mode` or `source`, is an error, and not something to skip. Only
  `\restrict`, `\unrestrict` and the first line of the dumps of MariaDB are left out, because the dumps have them.

## What it does not do

- It does not check that the SQL is right.
- In MySQL and MariaDB, a trigger without `DELIMITER` is cut, as in their client. Some editors do not cut it.
- It does not know SQL Server, where `GO` splits, or Oracle.

If you only use PostgreSQL and it is not a problem to compile C, [pg_query](https://crates.io/crates/pg_query) splits with
the parser of PostgreSQL itself.

## How it works

It goes once through the text, and it only knows quotes, comments, words and blocks. The rules are from the
documentation of [PostgreSQL](https://www.postgresql.org/docs/current/sql-syntax-lexical.html),
[SQLite](https://www.sqlite.org/lang_createtrigger.html),
[MySQL](https://dev.mysql.com/doc/refman/8.4/en/comments.html) and
[MariaDB](https://mariadb.com/docs/server/clients-and-utilities/mariadb-client), and from what their programs
do.

## Minimum supported Rust version

Rust 1.88. It has no dependencies.

## Contributing

Bug reports, ideas and pull requests are welcome. Read
[CONTRIBUTING.md](CONTRIBUTING.md) first, and use
[Discussions](https://github.com/fernandodilland/sqlcut/discussions) for questions.

## License

[sqlcut](https://github.com/fernandodilland/sqlcut) is released under the [MIT license](LICENSE).
Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland).
