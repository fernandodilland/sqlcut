# sqlcut

[English](../README.md) · [Español](README.es.md) · [Português](README.pt-BR.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · **日本語** · [简体中文](README.zh-CN.md)

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](../LICENSE)
[![crates.io version](https://img.shields.io/crates/v/sqlcut?style=social&logo=rust)](https://crates.io/crates/sqlcut)
[![crates.io downloads](https://img.shields.io/crates/d/sqlcut?style=social&logo=rust)](https://crates.io/crates/sqlcut)
[![docs.rs](https://img.shields.io/docsrs/sqlcut?style=social&logo=docsdotrs)](https://docs.rs/sqlcut)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/sqlcut/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/sqlcut/actions/workflows/ci.yml)

SQL ファイルを、各データベースの公式クライアントと同じように、文ごとに分けます。PostgreSQL、SQLite、MySQL、MariaDB に対応します。独立したライブラリで、どのデータベースの一部でもありません。

マイグレーションやテストデータのツールは、ファイルを受け取り、その文を一つずつ送らなければなりません。`;` で分ける方法は、トリガーや関数、`DELIMITER`、文字列の中の `;` が出てくるまではうまくいきます。

## 使い方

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

（「終わっていない文字列やコメント。行番号付き」、「お使いのクライアント。テキストはファイルにあるとおり」という意味です）

- `part.line()` と `part.range()` は、どこにあるかを示します。エラーを表示するときに使えます。
- `part.data()` には、`COPY … FROM stdin` に続く行が入っています。これは SQL ではありません。
- 空白とコメントしかないものは出てきません。

次は [list.rs](../examples/list.rs) のトリガーです。このプログラムは、お手元のファイルも読めます。

```text
line 2: CREATE TABLE orders (id INTEGER PRIMARY KEY, state TEXT) (56 bytes)
line 3: CREATE TRIGGER changed AFTER UPDATE ON orders BEGIN (174 bytes)
line 7: INSERT INTO orders VALUES (1, 'new; not paid') (46 bytes)
```

依存クレートはなく、テキストのコピーもしません。

## 対応する書き方

| データベース | |
|---|---|
| PostgreSQL | `$$…$$`、`$tag$…$tag$`、`E'…\'…'`、入れ子になったコメント、`$` を含む名前、`CREATE RULE … DO (…; …)`、中に `CASE … END` がある `BEGIN ATOMIC … END`、行を伴う `COPY … FROM stdin` |
| SQLite | `[a;b]`、`` `a;b` ``、`CREATE [TEMP] TRIGGER … END;`（`EXPLAIN` の後でも） |
| MySQL と MariaDB | `DELIMITER`、`'it\'s'`、`` `a;b` ``、`# …`、`5--1`（コメントではない）、`/*! … */`、`\G`、`;` のない `USE name` |

難しい断片をランダムに組み合わせたテキストで、公式プログラムと比べました。同じ文に分かれたテキストの数は、次のとおりです。

| プログラム | テキスト | 同じもの |
|---|---:|---:|
| `psql` 18.6 | 4,673 | すべて |
| `sqlite3_complete` 3.46.1 | 100,000 | すべて |
| `mariadb` 11.8.6 | 1,198 | すべて |

関数、トリガー、イベント、難しい行を含む、`pg_dump` のダンプと `mariadb-dump` のダンプでも、結果は同じでした。これらのテキストの一部は、テストに含まれています。MySQL のクライアントとは比べていません。

意図的な違いが五つあります。

- `E'a'` の次の行に別の文字列があると、PostgreSQL は全体を一つの文字列とみなします。このクレートも途中で切りません。
- `COPY` の行の後に `;` だけがあっても、単語のない文があっても、何も変わりません。その後の文は必ず出てきます。
- `DELIMITER` は、同じ行の `;` の後でも、コメントや空白だけの行の後でも使えます。そこでは、`mariadb` はそれをサーバーに送りますが、サーバーはそれを知りません。
- SQLite では、`/` や `go` だけの行で文が終わることはありません。`sqlite3` プログラムは、それを `;` のように扱って、そこで文を終わらせます。
- `\connect`、`.mode`、`source` のようなクライアントへの命令は、読み飛ばさずにエラーにします。取り除くのは、`\restrict`、`\unrestrict` と、MariaDB のダンプの最初の行だけです。ダンプに含まれているからです。

## このクレートがしないこと

- SQL が正しいかどうかは調べません。
- MySQL と MariaDB では、`DELIMITER` のないトリガーは、公式クライアントと同じように途中で切れます。切らないエディターもあります。
- `GO` で分ける SQL Server や、Oracle には対応していません。

PostgreSQL だけを使っていて、C のコンパイルが問題にならなければ、[pg_query](https://crates.io/crates/pg_query) が PostgreSQL 自身のパーサーで分けてくれます。

## 仕組み

テキストを最初から最後まで一度だけ読み、見分けるのは引用符、コメント、単語、ブロックだけです。規則は、[PostgreSQL](https://www.postgresql.org/docs/current/sql-syntax-lexical.html)、[SQLite](https://www.sqlite.org/lang_createtrigger.html)、[MySQL](https://dev.mysql.com/doc/refman/8.4/en/comments.html)、[MariaDB](https://mariadb.com/docs/server/clients-and-utilities/mariadb-client) のドキュメントと、それぞれのプログラムの動作から得ました。

## サポートする最小の Rust バージョン

Rust 1.88 です。依存クレートはありません。

## コントリビューション

バグ報告、アイデア、プルリクエストを歓迎します。まず [CONTRIBUTING.md](../CONTRIBUTING.md) をお読みください。質問には [Discussions](https://github.com/fernandodilland/sqlcut/discussions) をご利用ください。

## ライセンス

[sqlcut](https://github.com/fernandodilland/sqlcut) は [MIT ライセンス](../LICENSE)の下で公開されています。Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland).
