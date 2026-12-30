# sqlcut

[English](../README.md) · [Español](README.es.md) · [Português](README.pt-BR.md) · [Français](README.fr.md) · **Deutsch** · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](../LICENSE)
[![crates.io version](https://img.shields.io/crates/v/sqlcut?style=social&logo=rust)](https://crates.io/crates/sqlcut)
[![crates.io downloads](https://img.shields.io/crates/d/sqlcut?style=social&logo=rust)](https://crates.io/crates/sqlcut)
[![docs.rs](https://img.shields.io/docsrs/sqlcut?style=social&logo=docsdotrs)](https://docs.rs/sqlcut)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/sqlcut/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/sqlcut/actions/workflows/ci.yml)

Teilt eine SQL-Datei in ihre Anweisungen auf, wie der offizielle Client jeder Datenbank. Für PostgreSQL, SQLite,
MySQL und MariaDB. Es ist unabhängig und kein Teil von ihnen.

Ein Werkzeug für Migrationen oder Testdaten hat eine Datei und muss ihre Anweisungen einzeln senden. Am `;` zu
trennen klappt, bis ein Trigger, eine Funktion, ein `DELIMITER` oder ein `;` in einer Zeichenkette vorkommt.

## Verwendung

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

(„Eine Zeichenkette oder ein Kommentar ohne Ende, mit der Zeile“ und „dein Client, mit dem Text, wie er in der
Datei steht“)

- `part.line()` und `part.range()` sagen, wo die Anweisung steht, um einen Fehler anzuzeigen.
- `part.data()` enthält die Zeilen nach einem `COPY … FROM stdin`, die kein SQL sind.
- Was nur aus Leerzeichen und Kommentaren besteht, wird nicht ausgegeben.

Das ist der Trigger aus [list.rs](../examples/list.rs), das auch deine Dateien liest:

```text
line 2: CREATE TABLE orders (id INTEGER PRIMARY KEY, state TEXT) (56 bytes)
line 3: CREATE TRIGGER changed AFTER UPDATE ON orders BEGIN (174 bytes)
line 7: INSERT INTO orders VALUES (1, 'new; not paid') (46 bytes)
```

Es hat keine Abhängigkeiten und kopiert den Text nicht.

## Was es kennt

| Datenbank | |
|---|---|
| PostgreSQL | `$$…$$`, `$tag$…$tag$`, `E'…\'…'`, verschachtelte Kommentare, Namen mit `$`, `CREATE RULE … DO (…; …)`, `BEGIN ATOMIC … END` mit `CASE … END` darin und `COPY … FROM stdin` mit seinen Zeilen |
| SQLite | `[a;b]`, `` `a;b` ``, `CREATE [TEMP] TRIGGER … END;`, auch nach `EXPLAIN` |
| MySQL und MariaDB | `DELIMITER`, `'it\'s'`, `` `a;b` ``, `# …`, `5--1` (das kein Kommentar ist), `/*! … */`, `\G` und `USE name` ohne `;` |

Es wurde mit den offiziellen Programmen verglichen, mit Texten, die zufällig aus schwierigen Stücken
zusammengesetzt wurden. So viele Texte ergaben dieselben Anweisungen:

| Programm | Texte | Gleich |
|---|---:|---:|
| `psql` 18.6 | 4.673 | alle |
| `sqlite3_complete` 3.46.1 | 100.000 | alle |
| `mariadb` 11.8.6 | 1.198 | alle |

Auch ein Dump von `pg_dump` und einer von `mariadb-dump`, mit Funktionen, Triggern, Events und schwierigen Zeilen,
ergaben dasselbe. Ein Teil dieser Texte ist in den Tests. Gegen den Client von MySQL wurde es nicht ausgeführt.

Es gibt fünf Unterschiede, mit Absicht:

- `E'a'` mit einer weiteren Zeichenkette in der nächsten Zeile ist für PostgreSQL eine einzige Zeichenkette, und hier
  wird sie nie zerschnitten.
- Nach den Zeilen eines `COPY` ändert ein `;`, das allein steht, nichts, und eine Anweisung ohne Wörter auch nicht:
  Was folgt, wird immer ausgegeben.
- `DELIMITER` funktioniert auch nach einem `;` in derselben Zeile und nach einem Kommentar oder einer Zeile, die
  nur Leerzeichen enthält. Dort sendet `mariadb` es an den Server, der es nicht kennt.
- In SQLite beendet eine Zeile, die nur `/` oder `go` enthält, keine Anweisung. Das Programm `sqlite3` beendet sie
  dort, als stünde da ein `;`.
- Ein Befehl für den Client, etwa `\connect`, `.mode` oder `source`, ist ein Fehler und nichts, was übersprungen
  wird. Nur `\restrict`, `\unrestrict` und die erste Zeile der Dumps von MariaDB werden weggelassen, weil sie in
  den Dumps vorkommen.

## Was es nicht macht

- Es prüft nicht, ob das SQL richtig ist.
- In MySQL und MariaDB wird ein Trigger ohne `DELIMITER` zerschnitten, wie in ihrem Client. Manche Editoren
  zerschneiden ihn nicht.
- Es kennt weder SQL Server, wo `GO` trennt, noch Oracle.

Benutzt du nur PostgreSQL und stört es dich nicht, C zu kompilieren, trennt
[pg_query](https://crates.io/crates/pg_query) mit dem Parser von PostgreSQL selbst.

## Wie es funktioniert

Es geht einmal durch den Text und kennt nur Anführungszeichen, Kommentare, Wörter und Blöcke. Die Regeln stammen
aus der Dokumentation von [PostgreSQL](https://www.postgresql.org/docs/current/sql-syntax-lexical.html),
[SQLite](https://www.sqlite.org/lang_createtrigger.html),
[MySQL](https://dev.mysql.com/doc/refman/8.4/en/comments.html) und
[MariaDB](https://mariadb.com/docs/server/clients-and-utilities/mariadb-client) und aus dem, was ihre Programme
tun.

## Minimal unterstützte Rust-Version

Rust 1.88. Es hat keine Abhängigkeiten.

## Mitwirken

Fehlerberichte, Ideen und Pull Requests sind willkommen. Lies zuerst [CONTRIBUTING.md](../CONTRIBUTING.md) und
nutze die [Discussions](https://github.com/fernandodilland/sqlcut/discussions) für Fragen.

## Lizenz

[sqlcut](https://github.com/fernandodilland/sqlcut) wird unter der [MIT-Lizenz](../LICENSE) veröffentlicht.
Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland).
