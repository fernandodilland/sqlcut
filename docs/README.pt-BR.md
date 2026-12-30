# sqlcut

[English](../README.md) · [Español](README.es.md) · **Português** · [Français](README.fr.md) · [Deutsch](README.de.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](../LICENSE)
[![crates.io version](https://img.shields.io/crates/v/sqlcut?style=social&logo=rust)](https://crates.io/crates/sqlcut)
[![crates.io downloads](https://img.shields.io/crates/d/sqlcut?style=social&logo=rust)](https://crates.io/crates/sqlcut)
[![docs.rs](https://img.shields.io/docsrs/sqlcut?style=social&logo=docsdotrs)](https://docs.rs/sqlcut)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/sqlcut/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/sqlcut/actions/workflows/ci.yml)

Divide um arquivo SQL em instruções, como o cliente oficial de cada banco de dados. Para PostgreSQL, SQLite, MySQL e
MariaDB. É independente e não faz parte de nenhum deles.

Uma ferramenta de migrações ou de dados de teste tem um arquivo, e precisa enviar as instruções uma por uma. Dividir
em cada `;` funciona até que haja um gatilho (trigger), uma função, um `DELIMITER` ou um `;` dentro de um texto.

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

(“Um texto ou um comentário que não termina, com a sua linha”, e “o seu cliente, com o texto como está no arquivo”)

- `part.line()` e `part.range()` dizem onde a instrução está, para mostrar um erro.
- `part.data()` tem as linhas que vêm depois de um `COPY … FROM stdin`, que não são SQL.
- O que só tem espaços e comentários não sai.

Este é o gatilho do [list.rs](../examples/list.rs), que também lê os seus arquivos:

```text
line 2: CREATE TABLE orders (id INTEGER PRIMARY KEY, state TEXT) (56 bytes)
line 3: CREATE TRIGGER changed AFTER UPDATE ON orders BEGIN (174 bytes)
line 7: INSERT INTO orders VALUES (1, 'new; not paid') (46 bytes)
```

Ele não tem dependências e não copia o texto.

## O que ele conhece

| Banco de dados | |
|---|---|
| PostgreSQL | `$$…$$`, `$tag$…$tag$`, `E'…\'…'`, comentários dentro de outros, nomes com `$`, `CREATE RULE … DO (…; …)`, `BEGIN ATOMIC … END` com `CASE … END` dentro, e `COPY … FROM stdin` com as suas linhas |
| SQLite | `[a;b]`, `` `a;b` ``, `CREATE [TEMP] TRIGGER … END;`, também depois de `EXPLAIN` |
| MySQL e MariaDB | `DELIMITER`, `'it\'s'`, `` `a;b` ``, `# …`, `5--1` (que não é um comentário), `/*! … */`, `\G`, e `USE name` sem `;` |

Ele foi comparado com os programas oficiais, com textos aleatórios feitos de pedaços difíceis. Estes são os textos
que deram as mesmas instruções:

| Programa | Textos | Iguais |
|---|---:|---:|
| `psql` 18.6 | 4.673 | todos |
| `sqlite3_complete` 3.46.1 | 100.000 | todos |
| `mariadb` 11.8.6 | 1.198 | todos |

Um dump do `pg_dump` e outro do `mariadb-dump`, com funções, gatilhos, eventos e linhas difíceis, também deram o
mesmo. Uma parte desses textos está nos testes. Ele não foi comparado com o cliente do MySQL.

Há cinco diferenças, de propósito:

- `E'a'` com outro texto na linha seguinte é um texto só para o PostgreSQL, e aqui ele nunca é cortado.
- Depois das linhas de um `COPY`, um `;` sozinho não muda nada, e uma instrução sem palavras também não: o que vem
  depois sempre sai.
- `DELIMITER` também funciona depois de um `;` na mesma linha, e depois de um comentário ou de uma linha que só tem
  espaços. Nesses casos, o `mariadb` o envia ao servidor, que não o conhece.
- No SQLite, uma linha que só tem `/` ou `go` não termina uma instrução. O programa `sqlite3` a termina ali, como se
  fosse um `;`.
- Um comando para o cliente, como `\connect`, `.mode` ou `source`, é um erro, e não algo a pular. Só `\restrict`,
  `\unrestrict` e a primeira linha dos dumps do MariaDB são retirados, porque os dumps os trazem.

## O que ele não faz

- Ele não verifica se o SQL está certo.
- No MySQL e no MariaDB, um gatilho sem `DELIMITER` é cortado, como no cliente deles. Alguns editores não o cortam.
- Ele não conhece o SQL Server, em que quem divide é `GO`, nem o Oracle.

Se você só usa PostgreSQL e compilar C não é um problema, o [pg_query](https://crates.io/crates/pg_query) divide com
o parser do próprio PostgreSQL.

## Como funciona

Ele percorre o texto uma vez, e só conhece aspas, comentários, palavras e blocos. As regras vêm da documentação do
[PostgreSQL](https://www.postgresql.org/docs/current/sql-syntax-lexical.html), do
[SQLite](https://www.sqlite.org/lang_createtrigger.html), do
[MySQL](https://dev.mysql.com/doc/refman/8.4/en/comments.html) e do
[MariaDB](https://mariadb.com/docs/server/clients-and-utilities/mariadb-client), e do que os programas deles fazem.

## Versão mínima de Rust suportada

Rust 1.88. Ele não tem dependências.

## Como contribuir

Relatos de bugs, ideias e pull requests são bem-vindos. Leia primeiro o
[CONTRIBUTING.md](../CONTRIBUTING.md) e use as
[Discussions](https://github.com/fernandodilland/sqlcut/discussions) para perguntas.

## Licença

O [sqlcut](https://github.com/fernandodilland/sqlcut) é distribuído sob a [licença MIT](../LICENSE).
Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland).
