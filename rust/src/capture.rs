use crate::db::Db;
use anyhow::{ensure, Context, Result};
use rusqlite::params;
use std::fs::OpenOptions;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

#[cfg(windows)]
fn check_space(dir: &Path) -> Result<()> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    extern "system" {
        fn GetDiskFreeSpaceExW(path: *const u16, free: *mut u64, total: *mut u64, volume: *mut u64) -> i32;
    }
    let path: Vec<u16> = dir.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut available = 0;
    // The path is NUL-terminated. Only the caller's available byte count is requested.
    let ok = unsafe { GetDiskFreeSpaceExW(path.as_ptr(), &mut available, std::ptr::null_mut(), std::ptr::null_mut()) };
    if ok == 0 { return Err(std::io::Error::last_os_error().into()); }
    ensure!(available >= 32 * 1024 * 1024, "Low disk space. Free space on this drive before recording.");
    Ok(())
}
#[cfg(not(windows))]
fn check_space(_: &Path) -> Result<()> { Ok(()) }

impl Db {
    pub fn start_capture(&self, dir: &Path, title: &str, consent: &str, options: &str) -> Result<String> {
        check_space(dir)?;
        let id = uuid::Uuid::new_v4().simple().to_string();
        let path = dir.join(format!("{id}.webm"));
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        tx.execute("INSERT INTO sessions (id,title,created_at,status,stage,consent,options,audio_path)
                    VALUES (?1,?2,?3,'capturing','Unfinished recording',?4,?5,?6)",
            params![id,title,chrono::Utc::now().timestamp_millis() as f64 / 1000.,consent,options,path.to_string_lossy()])?;
        tx.execute("INSERT INTO captures (id) VALUES (?1)", [&id])?;
        tx.commit()?;
        Ok(id)
    }

    pub fn chunk_count(&self, id: &str) -> Result<u64> {
        Ok(self.conn.lock().unwrap().query_row("SELECT chunks FROM captures WHERE id=?1", [id], |r| r.get(0))?)
    }

    // One writer per database. A crash between sync and commit leaves a tail which
    // the next append or recovery truncates to the last committed byte offset.
    pub fn append_chunk(&self, id: &str, seq: u64, bytes: &[u8]) -> Result<u64> {
        ensure!(!bytes.is_empty(), "Empty chunk");
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        let (path, count, end, last): (String,u64,u64,u64) = tx.query_row(
            "SELECT audio_path,chunks,offset_bytes,previous FROM captures JOIN sessions USING(id)
             WHERE id=?1 AND status='capturing'", [id], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?)))?;
        let path = Path::new(&path);
        let mut file = OpenOptions::new().read(true).write(true).create(count==0).truncate(false).open(path)?;
        ensure!(file.metadata()?.len() >= end, "Saved recording is incomplete");
        if count > 0 && seq == count-1 {
            ensure!(end-last == bytes.len() as u64, "Conflicting retry");
            file.seek(SeekFrom::Start(last))?;
            let mut old = vec![0;bytes.len()];
            file.read_exact(&mut old)?;
            ensure!(old==bytes, "Conflicting retry");
            return Ok(count);
        }
        ensure!(seq==count, "Expected chunk {count}");
        check_space(path.parent().context("No recording directory")?)?;
        file.set_len(end)?;
        file.seek(SeekFrom::Start(end))?;
        file.write_all(bytes)?;
        file.sync_all()?;
        tx.execute("UPDATE captures SET chunks=chunks+1,previous=offset_bytes,offset_bytes=?2 WHERE id=?1",
            params![id,end+bytes.len() as u64])?;
        tx.commit()?;
        Ok(count+1)
    }

    pub fn finish_capture(&self, id: &str, expected: u64) -> Result<bool> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        let (path, count, end, status): (String,u64,u64,String) = tx.query_row(
            "SELECT audio_path,chunks,offset_bytes,status FROM captures JOIN sessions USING(id) WHERE id=?1",
            [id], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?)))?;
        ensure!(expected==count && count>0, "Recording is empty or still saving");
        if status!="capturing" { return Ok(false); }
        let file = OpenOptions::new().write(true).open(path)?;
        ensure!(file.metadata()?.len() >= end, "Saved recording is incomplete");
        file.set_len(end)?;
        file.sync_all()?;
        tx.execute("UPDATE sessions SET status='queued',stage='Audio saved' WHERE id=?1", [id])?;
        tx.commit()?;
        Ok(true)
    }

    pub fn retry(&self, id: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        ensure!(conn.execute("UPDATE sessions SET status='queued',stage='Queued',error=NULL,progress=0
            WHERE id=?1 AND status='error' AND length(audio_path)>0", [id])?==1, "Cannot retry this session");
        Ok(())
    }
}

#[test]
fn durable_ordered_capture_and_recovery() -> Result<()> {
    let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    let db_path = dir.join("test.db");
    let db = Db::open(&db_path)?;
    let id = db.start_capture(&dir, "test", "{}", "{}")?;
    assert!(db.finish_capture(&id,0).is_err());
    assert!(db.append_chunk(&id,1,b"bad").is_err());
    assert_eq!(db.append_chunk(&id,0,b"abc")?,1);
    assert_eq!(db.append_chunk(&id,0,b"abc")?,1);
    assert!(db.append_chunk(&id,0,b"bad").is_err());
    assert!(db.finish_capture(&id,2).is_err());
    let path = dir.join(format!("{id}.webm"));
    OpenOptions::new().append(true).open(&path)?.write_all(b"partial")?;
    drop(db);
    let db = Db::open(&db_path)?;
    assert_eq!(db.append_chunk(&id,1,b"def")?,2);
    OpenOptions::new().append(true).open(&path)?.write_all(b"partial")?;
    assert!(db.finish_capture(&id,2)?);
    assert!(!db.finish_capture(&id,2)?);
    assert!(db.append_chunk(&id,2,b"x").is_err());
    assert_eq!(std::fs::read(&path)?,b"abcdef");
    assert!(db.retry(&id).is_err());
    db.mark_interrupted()?;
    db.retry(&id)?;
    assert!(db.retry(&id).is_err());
    drop(db);
    std::fs::remove_file(path)?;
    std::fs::remove_file(db_path)?;
    std::fs::remove_dir(dir)?;
    Ok(())
}
