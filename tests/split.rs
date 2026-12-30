//! Cases one by one, and what has to be true for any text.

use proptest::prelude::*;
use sqlcut::{Database, Error, split};

const ALL: [Database; 3] = [Database::Postgres, Database::Sqlite, Database::Mysql];

fn parts(database: Database, sql: &str) -> Vec<&str> {
    split(database, sql)
        .map(|part| part.unwrap().sql())
        .collect()
}

fn error(database: Database, sql: &str) -> Error {
    split(database, sql).find_map(Result::err).unwrap()
}

#[test]
fn the_same_in_all() {
    for database in ALL {
        for (sql, expected) in [
            ("", &[][..]),
            (" \n;; ; -- a;b\n/* ; */", &[]),
            ("select 1", &["select 1"]),
            ("\u{feff}select 1;", &["select 1"]),
            (
                "-- first;\nselect ';' /* ; */ ; select 'it''s;' -- the end;\n;",
                &["select ';' /* ; */", "select 'it''s;' -- the end;"],
            ),
            (
                "begin; insert into t values (1); end; select 2",
                &["begin", "insert into t values (1)", "end", "select 2"],
            ),
        ] {
            assert_eq!(parts(database, sql), expected, "{database:?}: {sql}");
        }
    }
}

#[test]
fn postgres() {
    let function =
        "CREATE FUNCTION f() RETURNS int LANGUAGE plpgsql AS $f$ BEGIN RETURN 1; $$;$$ END; $f$";
    let atomic = "CREATE OR REPLACE PROCEDURE p() BEGIN ATOMIC SELECT CASE WHEN a THEN 1 END; DELETE FROM t; END";
    let rule = "CREATE RULE r AS ON INSERT TO t DO (SELECT 1; SELECT 2)";
    let all = [
        function,
        atomic,
        rule,
        r"SELECT E'a\';b'",
        r"SELECT '\'",
        "SELECT a$b$c",
        "/* /* ; */ ; */ SELECT $1",
    ];
    let file = all.join(" ;\n");
    let mut expected = all.to_vec();
    expected[6] = "SELECT $1";
    assert_eq!(parts(Database::Postgres, &file), expected);
    // The next line is part of the same text, as in the server.
    assert_eq!(
        parts(Database::Postgres, "SELECT E'a'\n '\\';'; SELECT 2"),
        ["SELECT E'a'\n '\\';'", "SELECT 2"]
    );
    assert_eq!(
        error(
            Database::Postgres,
            "\nSELECT 1;\n\\connect other\nSELECT 2;"
        ),
        Error::Command(3)
    );
    assert_eq!(
        error(Database::Postgres, "SELECT 1\n\\gset\n"),
        Error::Command(2)
    );
}

/// `psql` 18.6 sent the same to the server.
#[test]
fn postgres_as_psql() {
    for (sql, expected) in [
        (
            "create function case;select 1;",
            &["create function case", "select 1"][..],
        ),
        ("select E'a''\\';b';", &["select E'a''\\';b'"]),
        (
            "select E'a' 'b\\'; select 2;",
            &["select E'a' 'b\\'", "select 2"],
        ),
        (
            "select E'a'\x0b'b\\'; select 2;",
            &["select E'a'\x0b'b\\'", "select 2"],
        ),
        ("\x0b;select 1;\x0b\n", &["select 1"]),
    ] {
        assert_eq!(parts(Database::Postgres, sql), expected, "{sql:?}");
    }
}

#[test]
fn rows_of_a_copy() {
    let sql = "\\restrict abc\nCOPY t (a, b) FROM stdin;\n1\tit's; \\N\n\\.\n\nSELECT 1;\n\\unrestrict abc\n";
    let all: Vec<_> = split(Database::Postgres, sql).map(Result::unwrap).collect();
    assert_eq!(all.len(), 2);
    assert_eq!(
        (all[0].sql(), all[0].data()),
        ("COPY t (a, b) FROM stdin", Some("1\tit's; \\N\n"))
    );
    assert_eq!(
        (all[1].sql(), all[1].data(), all[1].line()),
        ("SELECT 1", None, 6)
    );
    for (rows, data) in [
        ("\n\\.\n", ""),
        ("\r\n1\r\n\\.\r\n", "1\r\n"),
        ("\n1\n", "1\n"),
        ("", ""),
    ] {
        let sql = format!("copy t from stdin;{rows}");
        assert_eq!(
            split(Database::Postgres, &sql)
                .next()
                .unwrap()
                .unwrap()
                .data(),
            Some(data),
            "{rows:?}"
        );
    }
    assert_eq!(
        error(
            Database::Postgres,
            "\ncopy t from stdin; select 1;\n1\n\\.\n"
        ),
        Error::Copy(2)
    );
    // These have no rows.
    for sql in [
        "copy t from 'stdin';",
        "copy t to stdout;",
        "copy (select a from stdin) to 'x';",
        "select a from stdin;",
    ] {
        assert_eq!(
            split(Database::Postgres, sql)
                .next()
                .unwrap()
                .unwrap()
                .data(),
            None,
            "{sql}"
        );
    }
    assert_eq!(
        split(Database::Sqlite, "copy t from stdin;")
            .next()
            .unwrap()
            .unwrap()
            .data(),
        None
    );
}

#[test]
fn sqlite() {
    let trigger = "CREATE TEMP TRIGGER g AFTER INSERT ON t BEGIN UPDATE t SET a = CASE WHEN a THEN 1 END; DELETE FROM u; END";
    let explained = format!("EXPLAIN QUERY PLAN {trigger}");
    let all = [
        trigger,
        "SELECT [a;b], `c;d`",
        &explained,
        "CREATE TABLE trigger_log (a)",
        "SELECT 1 # 2",
    ];
    assert_eq!(parts(Database::Sqlite, &all.join(";")), all);
    assert_eq!(
        error(Database::Sqlite, "SELECT 1;\n.mode csv\n"),
        Error::Command(2)
    );
    assert_eq!(parts(Database::Sqlite, "SELECT\n.5"), ["SELECT\n.5"]);
    // `sqlite3_complete` says the same.
    for sql in [
        "create trigger t after insert on a begin select 1;; select 2; end",
        "create trigger t after insert on a begin select 1;;; x; end",
    ] {
        assert_eq!(parts(Database::Sqlite, sql), [sql]);
    }
}

#[test]
fn mysql_with_g() {
    assert_eq!(
        parts(
            Database::Mysql,
            "select 1\\g\nselect 2\\G\nselect 3\\g select 4;"
        ),
        ["select 1", "select 2", "select 3", "select 4"]
    );
}

#[test]
fn mysql() {
    let trigger =
        "CREATE TRIGGER g BEFORE INSERT ON t FOR EACH ROW BEGIN SET @a = 1; SET @b = '//'; END";
    let sql = format!(
        "SELECT 1;\nDELIMITER //\n{trigger}//\ndelimiter ;\nSELECT 5--1, 'it\\'s;' # ;\n; SELECT 3"
    );
    assert_eq!(
        parts(Database::Mysql, &sql),
        [
            "SELECT 1",
            trigger,
            "SELECT 5--1, 'it\\'s;' # ;",
            "SELECT 3"
        ]
    );
    assert_eq!(
        parts(Database::Mysql, "/*!40101 SET a = 1 */; SELECT 1\\G"),
        ["/*!40101 SET a = 1 */", "SELECT 1"]
    );
    assert_eq!(
        parts(
            Database::Mysql,
            "USE shop\nSELECT 1;USE `a;b`;\r\nUSE c\r\nSELECT 2"
        ),
        ["USE shop", "SELECT 1", "USE `a;b`", "USE c", "SELECT 2"]
    );
    assert_eq!(
        parts(Database::Mysql, "--------\n--x;\nSELECT 1"),
        ["SELECT 1"]
    );
    assert_eq!(
        parts(Database::Mysql, "delimiter '$ $'\nSELECT 1$ $SELECT 2"),
        ["SELECT 1", "SELECT 2"]
    );
    assert_eq!(
        parts(Database::Mysql, "delimiter §\nSELECT 1 a§SELECT 2§"),
        ["SELECT 1 a", "SELECT 2"]
    );
    for bad in [
        "\ndelimiter\nselect 1;",
        "\ndelimiter;",
        "\ndelimiter a\\b\n",
        "\ndelimiter ''\n",
    ] {
        assert_eq!(error(Database::Mysql, bad), Error::Delimiter(2), "{bad:?}");
    }
    assert_eq!(
        error(Database::Mysql, "select 1;\nsource other.sql"),
        Error::Command(2)
    );
    assert_eq!(error(Database::Mysql, "select 1 \\c"), Error::Command(1));
}

#[test]
fn what_does_not_end() {
    for database in ALL {
        for open in ["'", "\"", "/*", "'a''", "/* *"] {
            let sql = format!("select 1;\n\nselect\n2, {open};\n");
            let mut all = split(database, &sql);
            assert_eq!(all.next().unwrap().unwrap().sql(), "select 1");
            assert_eq!(
                all.next(),
                Some(Err(Error::Unclosed(4))),
                "{database:?}: {open}"
            );
            assert_eq!(all.next(), None);
        }
    }
    assert_eq!(
        error(Database::Postgres, "select $a$ $b$ ;"),
        Error::Unclosed(1)
    );
    assert_eq!(
        error(Database::Postgres, "select E'\\'"),
        Error::Unclosed(1)
    );
    assert_eq!(error(Database::Sqlite, "select [a"), Error::Unclosed(1));
    assert_eq!(error(Database::Mysql, "select '\\"), Error::Unclosed(1));
    assert_eq!(
        Error::Unclosed(4).to_string(),
        "line 4: a text, a name or a comment starts here and does not end"
    );
}

/// Pieces that open and close things, and any letter.
fn text() -> impl Strategy<Value = String> {
    let pieces = [
        "'",
        "\"",
        "`",
        "[",
        "]",
        "$",
        "$$",
        "$a$",
        "/*",
        "*/",
        "/*!",
        "--",
        "#",
        "\n",
        "\r\n",
        " ",
        ";",
        "\\",
        "\\.\n",
        "(",
        ")",
        "E'",
        "delimiter ",
        "copy ",
        "from ",
        "stdin",
        "create ",
        "trigger ",
        "function ",
        "begin ",
        "case ",
        "end",
        "use ",
        "é",
        "//",
        "1",
        ".",
    ];
    let piece = prop_oneof![9 => prop::sample::select(pieces.to_vec()).prop_map(str::to_owned), 1 => any::<char>().prop_map(String::from)];
    prop::collection::vec(piece, 0..25).prop_map(|all| all.concat())
}

/// Statements that are right, with everything that a `;` can be inside of.
fn statements(database: Database) -> Vec<&'static str> {
    let mut all = vec![
        "select 1",
        "select ';'",
        "select \";\"",
        "select 1 /* ; */",
        "begin",
        "end",
        "select (1)",
        "commit",
        "select 'é;'",
    ];
    all.extend_from_slice(match database {
        Database::Postgres => &[
            "create function f() returns int as $a$ ; $$ ; $a$ language sql",
            "create procedure p() begin atomic select case when a then 1 end; end",
            "select E'\\';', 'a\\'",
            "create rule r as on insert to t do (select 1; select 2)",
            "select /* /* ; */ ; */ 1",
        ][..],
        Database::Sqlite => &[
            "create trigger g after insert on t begin select 1; end",
            "explain create temporary trigger g after insert on t begin select case when a then 1 end; end",
            "select [;], `;`",
        ],
        _ => &["select '\\';', `;`", "/*!40101 set @a = 1 */", "select 5--1", "select 1 # ;\n + 1"],
    });
    all
}

fn database_and_statements()
-> impl Strategy<Value = (Database, Vec<&'static str>, Vec<&'static str>)> {
    prop::sample::select(ALL.to_vec()).prop_flat_map(|database| {
        let between = vec![";", ";\n", " ;-- ;\n", ";;", ";/* ; */", "\n\n;\r\n "];
        let list = prop::collection::vec(prop::sample::select(statements(database)), 0..9);
        (
            Just(database),
            list,
            prop::collection::vec(prop::sample::select(between), 9),
        )
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2_000))]

    /// What is joined comes out the same.
    #[test]
    fn joined((database, list, between) in database_and_statements()) {
        let sql: String = list.iter().zip(&between).flat_map(|(sql, end)| [*sql, *end]).collect();
        prop_assert_eq!(parts(database, &sql), list);
    }

    /// It never panics, the positions are right, and between two statements there is nothing that is not blank.
    #[test]
    fn any_text(sql in text()) {
        for database in ALL {
            let mut end = 0;
            for part in split(database, &sql) {
                let Ok(part) = part else { break };
                let range = part.range();
                prop_assert!(!part.sql().is_empty() && range.start >= end);
                prop_assert_eq!(&sql[range.clone()], part.sql());
                prop_assert_eq!(part.line(), 1 + sql[..range.start].matches('\n').count());
                if database != Database::Mysql && end > 0 {
                    prop_assert_eq!(split(database, &sql[end..range.start]).find(|part| !matches!(part, Err(Error::Command(_)))), None);
                }
                end = range.end;
                if let Some(data) = part.data() {
                    let rows = sql[end..].find('\n').map_or(sql.len(), |line| end + line + 1);
                    prop_assert!(sql[rows..].starts_with(data));
                    end = rows + data.len();
                    end += sql[end..].find('\n').map_or(sql.len() - end, |line| line + 1);
                }
            }
        }
    }
}
