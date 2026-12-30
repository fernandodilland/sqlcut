# sqlcut

[English](../README.md) · **Español** · [Português](README.pt-BR.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](../LICENSE)
[![crates.io version](https://img.shields.io/crates/v/sqlcut?style=social&logo=rust)](https://crates.io/crates/sqlcut)
[![crates.io downloads](https://img.shields.io/crates/d/sqlcut?style=social&logo=rust)](https://crates.io/crates/sqlcut)
[![docs.rs](https://img.shields.io/docsrs/sqlcut?style=social&logo=docsdotrs)](https://docs.rs/sqlcut)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/sqlcut/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/sqlcut/actions/workflows/ci.yml)

Parte un archivo SQL en sus instrucciones, como el cliente oficial de cada base. Para PostgreSQL, SQLite, MySQL y
MariaDB. Es independiente y no es parte de ninguna de ellas.

Una herramienta de migraciones o de datos de prueba tiene un archivo y debe mandar sus instrucciones de una en una.
Partir por `;` funciona hasta que hay un disparador, una función, un `DELIMITER` o un `;` dentro de un texto.

## Uso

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

(«Un texto o un comentario que no termina, con su renglón», y «tu cliente, con el texto como está en el archivo»)

- `part.line()` y `part.range()` dicen dónde está, para señalar un error.
- `part.data()` tiene las filas que siguen a un `COPY … FROM stdin`, que no son SQL.
- Lo que solo tiene espacios y comentarios no sale.

Este es el disparador de [list.rs](../examples/list.rs), que también lee tus archivos:

```text
line 2: CREATE TABLE orders (id INTEGER PRIMARY KEY, state TEXT) (56 bytes)
line 3: CREATE TRIGGER changed AFTER UPDATE ON orders BEGIN (174 bytes)
line 7: INSERT INTO orders VALUES (1, 'new; not paid') (46 bytes)
```

No tiene dependencias y no copia el texto.

## Lo que conoce

| Base | |
|---|---|
| PostgreSQL | `$$…$$`, `$tag$…$tag$`, `E'…\'…'`, comentarios dentro de otros, nombres con `$`, `CREATE RULE … DO (…; …)`, `BEGIN ATOMIC … END` con `CASE … END` adentro, y `COPY … FROM stdin` con sus filas |
| SQLite | `[a;b]`, `` `a;b` ``, `CREATE [TEMP] TRIGGER … END;`, también después de `EXPLAIN` |
| MySQL y MariaDB | `DELIMITER`, `'it\'s'`, `` `a;b` ``, `# …`, `5--1` (que no es un comentario), `/*! … */`, `\G`, y `USE name` sin `;` |

Se comparó con los programas oficiales, con textos al azar hechos de pedazos difíciles. Estos dieron las mismas
instrucciones:

| Programa | Textos | Iguales |
|---|---:|---:|
| `psql` 18.6 | 4,673 | todos |
| `sqlite3_complete` 3.46.1 | 100,000 | todos |
| `mariadb` 11.8.6 | 1,198 | todos |

Un volcado de `pg_dump` y otro de `mariadb-dump`, con funciones, disparadores, eventos y filas difíciles, también dieron
lo mismo. Una parte de esos textos está en las pruebas. No se corrió contra el cliente de MySQL.

Hay cinco diferencias, a propósito:

- `E'a'` con otro texto en el renglón siguiente es un solo texto para PostgreSQL, y aquí nunca se corta.
- Después de las filas de un `COPY`, un `;` solo no cambia nada, y una instrucción sin palabras tampoco: lo que sigue
  siempre sale.
- `DELIMITER` también funciona después de un `;` en el mismo renglón, y después de un comentario o de un renglón con
  puros espacios. Ahí `mariadb` se lo manda al servidor, que no lo conoce.
- En SQLite, un renglón que solo tiene `/` o `go` no termina una instrucción. El programa `sqlite3` la termina ahí, como si
  fuera un `;`.
- Una orden para el cliente, como `\connect`, `.mode` o `source`, es un error y no algo que se salta. Solo se quitan
  `\restrict`, `\unrestrict` y el primer renglón de los volcados de MariaDB, porque los volcados los traen.

## Lo que no hace

- No revisa que el SQL esté bien.
- En MySQL y MariaDB, un disparador sin `DELIMITER` se corta, como en su cliente. Algunos editores no lo cortan.
- No conoce SQL Server, donde parte `GO`, ni Oracle.

Si solo usas PostgreSQL y no te pesa compilar C, [pg_query](https://crates.io/crates/pg_query) parte con el analizador
del propio PostgreSQL.

## Cómo funciona

Recorre el texto una vez, y solo sabe de comillas, comentarios, palabras y bloques. Las reglas salen de la documentación
de [PostgreSQL](https://www.postgresql.org/docs/current/sql-syntax-lexical.html),
[SQLite](https://www.sqlite.org/lang_createtrigger.html),
[MySQL](https://dev.mysql.com/doc/refman/8.4/en/comments.html) y
[MariaDB](https://mariadb.com/docs/server/clients-and-utilities/mariadb-client), y de lo que hacen sus
programas.

## Versión mínima de Rust

Rust 1.88. No tiene dependencias.

## Cómo contribuir

Los reportes de errores, las ideas y los pull requests son bienvenidos. Primero lee
[CONTRIBUTING.md](../CONTRIBUTING.md), y usa
[Discussions](https://github.com/fernandodilland/sqlcut/discussions) para las preguntas.

## Licencia

[sqlcut](https://github.com/fernandodilland/sqlcut) se publica bajo la [licencia MIT](../LICENSE).
Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland).
