# sqlcut

[English](../README.md) · [Español](README.es.md) · [Português](README.pt-BR.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [日本語](README.ja.md) · **简体中文**

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](../LICENSE)
[![crates.io version](https://img.shields.io/crates/v/sqlcut?style=social&logo=rust)](https://crates.io/crates/sqlcut)
[![crates.io downloads](https://img.shields.io/crates/d/sqlcut?style=social&logo=rust)](https://crates.io/crates/sqlcut)
[![docs.rs](https://img.shields.io/docsrs/sqlcut?style=social&logo=docsdotrs)](https://docs.rs/sqlcut)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/sqlcut/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/sqlcut/actions/workflows/ci.yml)

把一个 SQL 文件拆分成一条条语句，就像每种数据库的官方客户端那样。支持 PostgreSQL、SQLite、MySQL 和 MariaDB。它是独立的，不是其中任何一个的一部分。

用于迁移或测试数据的工具拿到一个文件，必须把其中的语句逐条发送。按 `;` 拆分是可行的，直到遇到触发器、函数、`DELIMITER`，或者字符串里面的 `;`。

## 用法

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

（“没有结束的字符串或注释，以及它所在的行”，以及“你的客户端，使用文件中原样的文本”）

- `part.line()` 和 `part.range()` 说明它在哪里，便于指出错误的位置。
- `part.data()` 包含 `COPY … FROM stdin` 之后的数据行，这些行不是 SQL。
- 只有空格和注释的内容不会输出。

下面是 [list.rs](../examples/list.rs) 中的触发器，这个例子也能读取你的文件：

```text
line 2: CREATE TABLE orders (id INTEGER PRIMARY KEY, state TEXT) (56 bytes)
line 3: CREATE TRIGGER changed AFTER UPDATE ON orders BEGIN (174 bytes)
line 7: INSERT INTO orders VALUES (1, 'new; not paid') (46 bytes)
```

它没有依赖项，也不会复制文本。

## 它认识什么

| 数据库 | |
|---|---|
| PostgreSQL | `$$…$$`、`$tag$…$tag$`、`E'…\'…'`、嵌套的注释、带 `$` 的名称、`CREATE RULE … DO (…; …)`、里面带有 `CASE … END` 的 `BEGIN ATOMIC … END`，以及 `COPY … FROM stdin` 和它的数据行 |
| SQLite | `[a;b]`、`` `a;b` ``、`CREATE [TEMP] TRIGGER … END;`，在 `EXPLAIN` 之后也可以 |
| MySQL 和 MariaDB | `DELIMITER`、`'it\'s'`、`` `a;b` ``、`# …`、`5--1`（它不是注释）、`/*! … */`、`\G`，以及不带 `;` 的 `USE name` |

它与官方程序做过比较，使用的是由棘手片段随机拼成的文本。下面是得到相同语句的文本数量：

| 程序 | 文本 | 相同 |
|---|---:|---:|
| `psql` 18.6 | 4,673 | 全部 |
| `sqlite3_complete` 3.46.1 | 100,000 | 全部 |
| `mariadb` 11.8.6 | 1,198 | 全部 |

`pg_dump` 的一份转储和 `mariadb-dump` 的一份转储，带有函数、触发器、事件和棘手的数据行，结果也相同。这些文本有一部分收录在测试中。没有与 MySQL 的客户端做过比较。

有五处差异是有意为之：

- 如果 `E'a'` 的下一行还有一个字符串，对 PostgreSQL 来说它们是同一个字符串，本 crate 也不会把它切断。
- 在 `COPY` 的数据行之后，单独的 `;` 或者不含任何单词的语句都不会改变任何东西：后面的内容总会输出。
- `DELIMITER` 出现在同一行的 `;` 之后，或者在注释之后，或者在只有空格的一行之后，也同样有效。在这些位置，`mariadb` 会把它发送给服务器，而服务器并不认识它。
- 在 SQLite 中，只有 `/` 或 `go` 的一行不会结束语句。`sqlite3` 程序会在那里结束语句，就像遇到了 `;` 一样。
- 给客户端的命令，例如 `\connect`、`.mode` 或 `source`，会被视为错误，而不是可以跳过的内容。只有 `\restrict`、`\unrestrict` 和 MariaDB 转储的第一行会被略去，因为转储中本来就有它们。

## 它不做什么

- 它不检查 SQL 是否正确。
- 在 MySQL 和 MariaDB 中，没有 `DELIMITER` 的触发器会被切断，和它们的客户端一样。有些编辑器不会切断它。
- 它不支持用 `GO` 拆分的 SQL Server，也不支持 Oracle。

如果你只使用 PostgreSQL，而且编译 C 代码对你来说不是问题，[pg_query](https://crates.io/crates/pg_query) 会用 PostgreSQL 自己的解析器来拆分。

## 工作原理

它把文本从头到尾扫描一遍，只认识引号、注释、单词和语句块。这些规则来自 [PostgreSQL](https://www.postgresql.org/docs/current/sql-syntax-lexical.html)、[SQLite](https://www.sqlite.org/lang_createtrigger.html)、[MySQL](https://dev.mysql.com/doc/refman/8.4/en/comments.html) 和 [MariaDB](https://mariadb.com/docs/server/clients-and-utilities/mariadb-client) 的文档，以及它们的程序的实际行为。

## 最低支持的 Rust 版本

Rust 1.88。它没有依赖项。

## 参与贡献

欢迎提交 bug 报告、想法和 pull request。请先阅读 [CONTRIBUTING.md](../CONTRIBUTING.md)，有问题请到 [Discussions](https://github.com/fernandodilland/sqlcut/discussions) 提问。

## 许可证

[sqlcut](https://github.com/fernandodilland/sqlcut) 基于 [MIT 许可证](../LICENSE)发布。Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland)。
