//! Compose asks the sole writer for a checkpoint through a private socket. No HTTP route or player data in Job output.
use std::fs;
use std::io::{self, Read};
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

use duckdb::{AccessMode, Config, Connection};
use tokio::io::AsyncWriteExt;
use tokio::net::UnixListener;

use crate::doc::parse_doc;
use crate::error::{ApiError, ApiResult};
use crate::store::{Db, Store};

fn save(db: &mut Db, path: &Path) -> ApiResult<()> {
    db.checkpoint()?;
    let temporary = path.with_extension("backup.partial");
    let publish = || -> io::Result<()> {
        fs::copy(path, &temporary)?;
        fs::rename(&temporary, path.with_extension("backup.duckdb"))
    };
    publish().map_err(|error| {
        let _ = fs::remove_file(temporary);
        ApiError::fault(error)
    })
}

pub fn serve(socket: &str, store: Store, db_path: String) -> io::Result<()> {
    // A container restart can leave its old socket in /tmp.
    if fs::symlink_metadata(socket).is_ok_and(|entry| entry.file_type().is_socket()) {
        fs::remove_file(socket)?;
    }
    let listener = UnixListener::bind(socket)?;
    fs::set_permissions(socket, fs::Permissions::from_mode(0o600))?;
    tokio::spawn(async move {
        loop {
            let (mut client, _) = match listener.accept().await {
                Ok(connection) => connection,
                Err(error) => {
                    // A temporary file descriptor shortage must not disable saves until the next restart.
                    eprintln!("recovery socket accept failed ({:?}), retry in one second", error.kind());
                    tokio::time::sleep(Duration::from_secs(1)).await;
                    continue;
                }
            };
            let path = db_path.clone();
            if store.call(move |db| save(db, Path::new(&path))).await.is_ok() {
                let _ = client.write_all(b"saved").await;
            }
        }
    });
    Ok(())
}

/// Read the recovery copy just as the server reads a saved session. Never open the live file from the command.
fn verify(path: &Path) -> ApiResult<usize> {
    let config = Config::default().access_mode(AccessMode::ReadOnly)?.max_memory("256MB")?.threads(2)?;
    let conn = Connection::open_with_flags(path.with_extension("backup.duckdb"), config)?;
    let mut query = conn.prepare("FROM sessions SELECT doc::JSON::VARCHAR")?;
    let mut count = 0;
    for item in query.query_map([], |row| row.get::<_, String>(0))? {
        parse_doc(serde_json::from_str(&item?).map_err(ApiError::fault)?).map_err(ApiError::fault)?;
        count += 1;
    }
    Ok(count)
}

pub fn command(db_path: &str) -> i32 {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    match args.as_slice() {
        [name, mode] if name == "sessions" && mode == "save" => {
            let mut reply = String::new();
            let socket = crate::required_env("SESSION_BACKUP_SOCKET");
            if UnixStream::connect(socket).and_then(|mut stream| stream.read_to_string(&mut reply)).is_ok() && reply == "saved" {
                println!("Saved the DuckDB recovery copy.");
                return 0;
            }
        }
        [name, mode] if name == "sessions" && mode == "verify" => {
            if let Ok(count) = verify(Path::new(db_path)) {
                println!("Verified {count} sessions in the recovery copy.");
                return 0;
            }
        }
        _ => {
            eprintln!("Usage: tick3d-server sessions save|verify");
            return 2;
        }
    }
    eprintln!("Session recovery command failed.");
    1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::live::Live;
    use tick3d_core::clock::NO_LIMIT;
    use tokio::io::AsyncReadExt;

    #[tokio::test]
    async fn a_save_after_a_disconnect_restores_into_a_fresh_store() {
        let dir = Path::new("/tmp").join(format!("tick3d-socket-{}", rand::random::<u64>()));
        fs::create_dir(&dir).unwrap();
        let socket = dir.join("save.sock");
        let path = dir.join("tick3d.duckdb");
        let live = Live::new();
        let store = Store::open(path.to_str().unwrap(), live.clone()).unwrap();
        live.set_store(store.clone());
        serve(socket.to_str().unwrap(), store.clone(), path.to_str().unwrap().to_owned()).unwrap();
        assert_eq!(fs::metadata(&socket).unwrap().permissions().mode() & 0o777, 0o600);
        drop(UnixStream::connect(&socket).unwrap());
        let game = store.call(|db| db.create("0123456789abcdef-test", "Recovered", NO_LIMIT)).await.unwrap();
        let mut client = tokio::net::UnixStream::connect(&socket).await.unwrap();
        let mut reply = String::new();
        tokio::time::timeout(Duration::from_secs(5), client.read_to_string(&mut reply)).await.unwrap().unwrap();
        assert_eq!(reply, "saved");
        store.call(Db::close).await.unwrap();
        assert_eq!(verify(&path).unwrap(), 1);

        let restored = dir.join("restored.duckdb");
        fs::copy(path.with_extension("backup.duckdb"), &restored).unwrap();
        let live = Live::new();
        let store = Store::open(restored.to_str().unwrap(), live.clone()).unwrap();
        live.set_store(store.clone());
        let row = store.call(move |db| db.load(&game.code)).await.unwrap();
        assert_eq!(row.doc.name, "Recovered");
        store.call(Db::close).await.unwrap();
        fs::remove_dir_all(dir).unwrap();
    }

    #[tokio::test]
    async fn a_copy_includes_unsaved_sessions_and_survives_a_failed_replacement() {
        let dir = std::env::temp_dir().join(format!("tick3d-recovery-{}", rand::random::<u64>()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("tick3d.duckdb");
        let live = Live::new();
        let store = Store::open(path.to_str().unwrap(), live.clone()).unwrap();
        live.set_store(store.clone());
        assert!(verify(&path).is_err());
        let first = path.clone();
        store
            .call(move |db| {
                db.create("0123456789abcdef-test", "First", NO_LIMIT)?;
                assert_eq!(db.dirty_codes().len(), 1);
                save(db, &first)?;
                assert!(db.dirty_codes().is_empty());
                db.create("0123456789abcdef-test", "Second", NO_LIMIT)?;
                Ok(())
            })
            .await
            .unwrap();
        assert_eq!(verify(&path).unwrap(), 1);
        let partial = path.with_extension("backup.partial");
        fs::create_dir(&partial).unwrap();
        let second = path.clone();
        assert!(store.call(move |db| save(db, &second)).await.is_err());
        assert_eq!(verify(&path).unwrap(), 1);
        fs::remove_dir(partial).unwrap();
        let retry = path.clone();
        store.call(move |db| save(db, &retry)).await.unwrap();
        assert_eq!(verify(&path).unwrap(), 2);
        let copy = path.with_extension("backup.duckdb");
        Connection::open(copy).unwrap().execute_batch("UPDATE sessions SET doc = '{}'::JSON::VARIANT").unwrap();
        assert!(verify(&path).is_err());
        store.call(Db::close).await.unwrap();
        fs::remove_dir_all(dir).unwrap();
    }
}
