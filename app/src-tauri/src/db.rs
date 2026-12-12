//! SQLite metadata: projects and builds. Project files and APKs live on the filesystem.
use crate::error::AppResult;
use crate::paths;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Mutex;

pub struct Db(pub Mutex<Connection>);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectRow {
    pub id: String,
    pub name: String,
    pub package: String,
    pub path: String,
    pub description: String,
    pub prompt: String,
    pub created: String,
    pub updated: String,
    pub status: String,
    pub last_apk: Option<String>,
    pub icon_color: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuildRow {
    pub id: String,
    pub project_id: String,
    pub project_name: String,
    pub started: String,
    pub finished: Option<String>,
    pub duration_ms: i64,
    pub build_type: String,
    pub status: String,
    pub apk_path: Option<String>,
    pub apk_size: i64,
    pub log_path: Option<String>,
    pub validation: serde_json::Value,
    pub attempts: i64,
    pub message: String,
}

impl Db {
    pub fn open_default() -> AppResult<Db> {
        std::fs::create_dir_all(paths::data_dir())?;
        Db::open(&paths::db_path())
    }

    pub fn open(path: &Path) -> AppResult<Db> {
        let c = Connection::open(path)?;
        c.execute_batch(
            "PRAGMA journal_mode=WAL;
             CREATE TABLE IF NOT EXISTS projects(
               id TEXT PRIMARY KEY, name TEXT NOT NULL, package TEXT NOT NULL, path TEXT NOT NULL,
               description TEXT NOT NULL DEFAULT '', prompt TEXT NOT NULL DEFAULT '',
               created TEXT NOT NULL, updated TEXT NOT NULL, status TEXT NOT NULL DEFAULT 'new',
               last_apk TEXT, icon_color TEXT NOT NULL DEFAULT '#6750A4');
             CREATE TABLE IF NOT EXISTS builds(
               id TEXT PRIMARY KEY, project_id TEXT NOT NULL, started TEXT NOT NULL, finished TEXT,
               duration_ms INTEGER NOT NULL DEFAULT 0, build_type TEXT NOT NULL, status TEXT NOT NULL,
               apk_path TEXT, apk_size INTEGER NOT NULL DEFAULT 0, log_path TEXT,
               validation TEXT NOT NULL DEFAULT '{}', attempts INTEGER NOT NULL DEFAULT 0,
               message TEXT NOT NULL DEFAULT '');
             CREATE INDEX IF NOT EXISTS builds_project ON builds(project_id);",
        )?;
        Ok(Db(Mutex::new(c)))
    }

    pub fn upsert_project(&self, p: &ProjectRow) -> AppResult<()> {
        let c = self.0.lock().unwrap();
        c.execute(
            "INSERT INTO projects(id,name,package,path,description,prompt,created,updated,status,last_apk,icon_color)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)
             ON CONFLICT(id) DO UPDATE SET name=?2,package=?3,path=?4,description=?5,prompt=?6,updated=?8,status=?9,last_apk=?10,icon_color=?11",
            params![p.id, p.name, p.package, p.path, p.description, p.prompt, p.created, p.updated, p.status, p.last_apk, p.icon_color],
        )?;
        Ok(())
    }

    fn row_project(r: &rusqlite::Row) -> rusqlite::Result<ProjectRow> {
        Ok(ProjectRow {
            id: r.get(0)?, name: r.get(1)?, package: r.get(2)?, path: r.get(3)?, description: r.get(4)?,
            prompt: r.get(5)?, created: r.get(6)?, updated: r.get(7)?, status: r.get(8)?, last_apk: r.get(9)?,
            icon_color: r.get(10)?,
        })
    }

    pub fn projects(&self) -> AppResult<Vec<ProjectRow>> {
        let c = self.0.lock().unwrap();
        let mut st = c.prepare("SELECT id,name,package,path,description,prompt,created,updated,status,last_apk,icon_color FROM projects ORDER BY updated DESC")?;
        let rows = st.query_map([], Self::row_project)?.collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn project(&self, id: &str) -> AppResult<Option<ProjectRow>> {
        let c = self.0.lock().unwrap();
        Ok(c.query_row(
            "SELECT id,name,package,path,description,prompt,created,updated,status,last_apk,icon_color FROM projects WHERE id=?1",
            [id], Self::row_project).optional()?)
    }

    pub fn delete_project(&self, id: &str) -> AppResult<()> {
        let c = self.0.lock().unwrap();
        c.execute("DELETE FROM projects WHERE id=?1", [id])?;
        Ok(())
    }

    pub fn set_project_status(&self, id: &str, status: &str, apk: Option<&str>) -> AppResult<()> {
        let c = self.0.lock().unwrap();
        let now = chrono::Local::now().to_rfc3339();
        if let Some(a) = apk {
            c.execute("UPDATE projects SET status=?2, last_apk=?3, updated=?4 WHERE id=?1", params![id, status, a, now])?;
        } else {
            c.execute("UPDATE projects SET status=?2, updated=?3 WHERE id=?1", params![id, status, now])?;
        }
        Ok(())
    }

    pub fn insert_build(&self, b: &BuildRow) -> AppResult<()> {
        let c = self.0.lock().unwrap();
        c.execute(
            "INSERT OR REPLACE INTO builds(id,project_id,started,finished,duration_ms,build_type,status,apk_path,apk_size,log_path,validation,attempts,message)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)",
            params![b.id, b.project_id, b.started, b.finished, b.duration_ms, b.build_type, b.status, b.apk_path, b.apk_size, b.log_path,
                    b.validation.to_string(), b.attempts, b.message],
        )?;
        Ok(())
    }

    pub fn builds(&self, project_id: Option<&str>, limit: i64) -> AppResult<Vec<BuildRow>> {
        let c = self.0.lock().unwrap();
        let sql = "SELECT b.id,b.project_id,COALESCE(p.name,'(deleted)'),b.started,b.finished,b.duration_ms,b.build_type,b.status,b.apk_path,b.apk_size,b.log_path,b.validation,b.attempts,b.message
                   FROM builds b LEFT JOIN projects p ON p.id=b.project_id WHERE (?1 IS NULL OR b.project_id=?1) ORDER BY b.started DESC LIMIT ?2";
        let mut st = c.prepare(sql)?;
        let rows = st.query_map(params![project_id, limit], |r| {
            let v: String = r.get(11)?;
            Ok(BuildRow {
                id: r.get(0)?, project_id: r.get(1)?, project_name: r.get(2)?, started: r.get(3)?, finished: r.get(4)?,
                duration_ms: r.get(5)?, build_type: r.get(6)?, status: r.get(7)?, apk_path: r.get(8)?, apk_size: r.get(9)?,
                log_path: r.get(10)?, validation: serde_json::from_str(&v).unwrap_or_default(), attempts: r.get(12)?, message: r.get(13)?,
            })
        })?.collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn stats(&self) -> AppResult<serde_json::Value> {
        let c = self.0.lock().unwrap();
        let n = |sql: &str| -> i64 { c.query_row(sql, [], |r| r.get(0)).unwrap_or(0) };
        Ok(serde_json::json!({
            "projects": n("SELECT COUNT(*) FROM projects"),
            "builds": n("SELECT COUNT(*) FROM builds"),
            "successful_builds": n("SELECT COUNT(*) FROM builds WHERE status='SUCCESS'"),
            "failed_builds": n("SELECT COUNT(*) FROM builds WHERE status='FAILED'"),
            "apks": n("SELECT COUNT(*) FROM builds WHERE status='SUCCESS' AND apk_path IS NOT NULL"),
            "avg_build_ms": n("SELECT COALESCE(CAST(AVG(duration_ms) AS INTEGER),0) FROM builds WHERE status='SUCCESS'"),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip() {
        let d = tempfile::tempdir().unwrap();
        let db = Db::open(&d.path().join("t.sqlite")).unwrap();
        let p = ProjectRow { id: "1".into(), name: "Todo".into(), package: "com.x.todo".into(), path: "/tmp/x".into(),
            description: String::new(), prompt: "p".into(), created: "c".into(), updated: "u".into(), status: "new".into(),
            last_apk: None, icon_color: "#000".into() };
        db.upsert_project(&p).unwrap();
        assert_eq!(db.projects().unwrap().len(), 1);
        db.set_project_status("1", "SUCCESS", Some("/a.apk")).unwrap();
        assert_eq!(db.project("1").unwrap().unwrap().last_apk.as_deref(), Some("/a.apk"));
        assert_eq!(db.stats().unwrap()["projects"], 1);
    }
}
