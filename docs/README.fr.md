# sqlcut

[English](../README.md) · [Español](README.es.md) · [Português](README.pt-BR.md) · **Français** · [Deutsch](README.de.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](../LICENSE)
[![crates.io version](https://img.shields.io/crates/v/sqlcut?style=social&logo=rust)](https://crates.io/crates/sqlcut)
[![crates.io downloads](https://img.shields.io/crates/d/sqlcut?style=social&logo=rust)](https://crates.io/crates/sqlcut)
[![docs.rs](https://img.shields.io/docsrs/sqlcut?style=social&logo=docsdotrs)](https://docs.rs/sqlcut)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/sqlcut/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/sqlcut/actions/workflows/ci.yml)

Découpe un fichier SQL en instructions, comme le client officiel de chaque base de données. Pour PostgreSQL, SQLite,
MySQL et MariaDB. Il est indépendant, et ne fait partie d'aucune d'elles.

Un outil de migrations ou de données de test a un fichier, et doit envoyer ses instructions une par une. Découper à
chaque `;` fonctionne jusqu'à ce qu'il y ait un déclencheur, une fonction, un `DELIMITER` ou un `;` à l'intérieur
d'un texte.

## Utilisation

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

(« Un texte ou un commentaire qui ne se termine pas, avec sa ligne », et « votre client, avec le texte tel qu'il est
dans le fichier »)

- `part.line()` et `part.range()` disent où se trouve l'instruction, pour signaler une erreur.
- `part.data()` contient les lignes qui suivent un `COPY … FROM stdin`, qui ne sont pas du SQL.
- Ce qui ne contient que des espaces et des commentaires ne ressort pas.

Voici le déclencheur de [list.rs](../examples/list.rs), qui lit aussi vos fichiers :

```text
line 2: CREATE TABLE orders (id INTEGER PRIMARY KEY, state TEXT) (56 bytes)
line 3: CREATE TRIGGER changed AFTER UPDATE ON orders BEGIN (174 bytes)
line 7: INSERT INTO orders VALUES (1, 'new; not paid') (46 bytes)
```

Il n'a aucune dépendance, et ne copie pas le texte.

## Ce qu'il connaît

| Base de données | |
|---|---|
| PostgreSQL | `$$…$$`, `$tag$…$tag$`, `E'…\'…'`, les commentaires imbriqués, les noms avec `$`, `CREATE RULE … DO (…; …)`, `BEGIN ATOMIC … END` avec `CASE … END` à l'intérieur, et `COPY … FROM stdin` avec ses lignes |
| SQLite | `[a;b]`, `` `a;b` ``, `CREATE [TEMP] TRIGGER … END;`, aussi après `EXPLAIN` |
| MySQL et MariaDB | `DELIMITER`, `'it\'s'`, `` `a;b` ``, `# …`, `5--1` (qui n'est pas un commentaire), `/*! … */`, `\G`, et `USE name` sans `;` |

Il a été comparé aux programmes officiels, avec des textes aléatoires faits de morceaux difficiles. Voici combien de
textes ont donné les mêmes instructions :

| Programme | Textes | Identiques |
|---|---:|---:|
| `psql` 18.6 | 4 673 | tous |
| `sqlite3_complete` 3.46.1 | 100 000 | tous |
| `mariadb` 11.8.6 | 1 198 | tous |

Un dump de `pg_dump` et un autre de `mariadb-dump`, avec des fonctions, des déclencheurs, des événements et des
lignes difficiles, ont aussi donné le même résultat. Une partie de ces textes est dans les tests. Il n'a pas été
comparé au client de MySQL.

Il y a cinq différences, toutes voulues :

- `E'a'` avec un autre texte à la ligne suivante n'est qu'un seul texte pour PostgreSQL, et ici il n'est jamais coupé.
- Après les lignes d'un `COPY`, un `;` seul ne change rien, et une instruction sans aucun mot non plus : ce qui suit
  ressort toujours.
- `DELIMITER` fonctionne aussi après un `;` sur la même ligne, et après un commentaire ou une ligne qui ne contient
  que des espaces. Dans ces cas, `mariadb` l'envoie au serveur, qui ne le connaît pas.
- Dans SQLite, une ligne qui ne contient que `/` ou `go` ne termine pas une instruction. Le programme `sqlite3` la
  termine là, comme si c'était un `;`.
- Une commande destinée au client, comme `\connect`, `.mode` ou `source`, est une erreur, et non quelque chose à
  sauter. Seuls `\restrict`, `\unrestrict` et la première ligne des dumps de MariaDB sont retirés, car les dumps les
  contiennent.

## Ce qu'il ne fait pas

- Il ne vérifie pas que le SQL est correct.
- Dans MySQL et MariaDB, un déclencheur sans `DELIMITER` est coupé, comme dans leur client. Certains éditeurs ne le
  coupent pas.
- Il ne connaît ni SQL Server, où c'est `GO` qui sépare, ni Oracle.

Si vous n'utilisez que PostgreSQL et que compiler du C ne vous gêne pas,
[pg_query](https://crates.io/crates/pg_query) découpe avec l'analyseur de PostgreSQL lui-même.

## Comment il fonctionne

Il parcourt le texte une seule fois, et ne connaît que les guillemets, les commentaires, les mots et les blocs. Les
règles viennent de la documentation de [PostgreSQL](https://www.postgresql.org/docs/current/sql-syntax-lexical.html),
de [SQLite](https://www.sqlite.org/lang_createtrigger.html), de
[MySQL](https://dev.mysql.com/doc/refman/8.4/en/comments.html) et de
[MariaDB](https://mariadb.com/docs/server/clients-and-utilities/mariadb-client), et de ce que font leurs programmes.

## Version minimale de Rust prise en charge

Rust 1.88. Il n'a aucune dépendance.

## Contribuer

Les signalements de bugs, les idées et les pull requests sont les bienvenus. Lisez d'abord
[CONTRIBUTING.md](../CONTRIBUTING.md), et utilisez les
[Discussions](https://github.com/fernandodilland/sqlcut/discussions) pour vos questions.

## Licence

[sqlcut](https://github.com/fernandodilland/sqlcut) est distribué sous la [licence MIT](../LICENSE).
Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland).
