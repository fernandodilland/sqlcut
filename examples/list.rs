//! Lists the statements of a file: `cargo run --example list -- sqlite file.sql`. Without a file, it uses a short one.

use sqlcut::{Database, split};
use std::{env, error::Error, fs};

const SCRIPT: &str = "\
-- Orders; and their history
CREATE TABLE orders (id INTEGER PRIMARY KEY, state TEXT);
CREATE TRIGGER changed AFTER UPDATE ON orders BEGIN
  INSERT INTO history VALUES (new.id, CASE new.state WHEN 'paid' THEN 1 END);
  DELETE FROM pending WHERE id = new.id;
END;
INSERT INTO orders VALUES (1, 'new; not paid');
";

fn main() -> Result<(), Box<dyn Error>> {
    let mut arguments = env::args().skip(1);
    let database = match arguments.next().as_deref() {
        None | Some("sqlite") => Database::Sqlite,
        Some("postgres") => Database::Postgres,
        Some("mysql" | "mariadb") => Database::Mysql,
        Some(other) => {
            return Err(format!("{other}: use postgres, sqlite, mysql or mariadb").into());
        }
    };
    let script = arguments
        .next()
        .map_or_else(|| Ok(SCRIPT.to_owned()), fs::read_to_string)?;
    for part in split(database, &script) {
        let part = part?;
        let first = part.sql().lines().next().unwrap_or_default();
        println!("line {}: {first} ({} bytes)", part.line(), part.sql().len());
    }
    Ok(())
}
