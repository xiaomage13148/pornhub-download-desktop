use crate::{engine, model::*};
use rusqlite::{params, Connection, OptionalExtension};
use std::{
    collections::HashSet,
    io::Write,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Mutex,
    },
    time::{SystemTime, UNIX_EPOCH},
};

pub struct Store {
    db: Connection,
    pub config: Settings,
    pub jobs: Vec<Job>,
    pub preview: Option<(String, PathBuf, Vec<Video>)>,
    pub progress: String,
    pub notice: String,
}

fn write_job(db: &Connection, j: &Job) -> Res<()> {
    db.execute(
        "INSERT OR REPLACE INTO jobs (id, data) VALUES (?1,?2)",
        params![j.key, serde_json::to_string(j)?],
    )?;
    Ok(())
}
impl Store {
    pub fn open(db: Connection, default: PathBuf) -> Res<Self> {
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS jobs (id INTEGER PRIMARY KEY, data TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS settings (id INTEGER PRIMARY KEY, data TEXT NOT NULL);",
        )?;
        let config = match db
            .query_row("SELECT data FROM settings WHERE id=1", [], |r| {
                r.get::<_, String>(0)
            })
            .optional()?
        {
            Some(val) => serde_json::from_str(&val)?,
            None => Settings {
                root: default.to_string_lossy().into_owned(),
                quality: "best".into(),
                ..Default::default()
            },
        };
        let mut jobs = vec![];
        {
            let mut stmt = db.prepare("SELECT data FROM jobs ORDER BY id")?;
            for data in stmt.query_map([], |r| r.get::<_, String>(0))? {
                let mut job: Job = serde_json::from_str(&data?)?;
                match job.status.as_str() {
                    "running" | "queued" | "pausing" => job.status = "paused".into(),
                    "canceling" => job.status = "canceled".into(),
                    _ => {}
                }
                jobs.push(job);
            }
        }
        Ok(Self {
            db,
            config,
            jobs,
            preview: None,
            progress: String::new(),
            notice: String::new(),
        })
    }
    pub fn save(&mut self, settings: Settings) -> Res<()> {
        settings.check()?;
        self.db.execute(
            "INSERT OR REPLACE INTO settings VALUES(1,?1)",
            [serde_json::to_string(&settings)?],
        )?;
        self.config = settings;
        self.preview = None;
        Ok(())
    }
    pub fn add(&mut self, ids: Vec<String>) -> Res<usize> {
        let (author, dir, list) = self.preview.as_ref().ok_or("请重新解析列表")?;
        let mut selected: HashSet<_> = ids.into_iter().collect();
        let occupied: HashSet<_> = self
            .jobs
            .iter()
            .filter(|j| {
                j.dir == *dir && !j.done() && j.status != "canceled" && j.status != "failed"
            })
            .map(|j| &j.video.id)
            .collect();
        let mut new = vec![];
        let tx = self.db.transaction()?;
        let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs() as i64;
        for v in list {
            if !selected.remove(&v.id) || occupied.contains(&v.id) {
                continue;
            }
            let job = Job {
                key: self.jobs.last().map_or(0, |j| j.key) + new.len() as i64 + 1,
                dir: dir.clone(),
                author: author.clone(),
                video: v.clone(),
                created: now,
                quality: self.config.quality.clone(),
                error: String::new(),
                status: "queued".into(),
            };
            write_job(&tx, &job)?;
            new.push(job);
        }
        if !selected.is_empty() {
            return Err("预览已失效，请重新解析".into());
        }
        if new.is_empty() {
            return Err("所选条目已在队列中，请到下载任务查看".into());
        }
        tx.commit()?;
        let count = new.len();
        self.jobs.extend(new);
        Ok(count)
    }
    pub fn update(&mut self, j: Job) -> Res<()> {
        let target = self
            .jobs
            .iter_mut()
            .find(|x| x.key == j.key)
            .ok_or("任务不存在")?;
        write_job(&self.db, &j)?;
        *target = j;
        Ok(())
    }
    pub fn action(&mut self, key: i64, action: &str) -> Res<()> {
        let mut j = self
            .jobs
            .iter()
            .find(|x| x.key == key)
            .ok_or("任务不存在")?
            .clone();
        if action == "resume"
            && self.jobs.iter().any(|x| {
                x.key != key
                    && x.dir == j.dir
                    && x.video.id == j.video.id
                    && matches!(
                        x.status.as_str(),
                        "running" | "queued" | "paused" | "pausing"
                    )
            })
        {
            return Err("此视频已有待处理任务".into());
        }
        j.transition(action)?;
        self.update(j)
    }
    pub fn completed(&self, dir: &Path) -> Vec<Video> {
        let mut seen = HashSet::new();
        self.jobs
            .iter()
            .rev()
            .filter(|j| j.dir == dir && j.done() && seen.insert(&j.video.id))
            .map(|j| j.video.clone())
            .collect()
    }
}

pub struct AppState {
    pub store: Mutex<Store>,
    pub probing: AtomicBool,
    pub cancel: AtomicBool,
    pub wake: mpsc::Sender<()>,
    pub closing: AtomicBool,
}
pub type Shared = Arc<AppState>;
impl AppState {
    pub fn start(store: Store) -> Shared {
        let (wake, rx) = mpsc::channel();
        let state = Arc::new(Self {
            store: Mutex::new(store),
            probing: AtomicBool::new(false),
            cancel: AtomicBool::new(false),
            wake,
            closing: AtomicBool::new(false),
        });
        let worker = Arc::downgrade(&state);
        std::thread::spawn(move || {
            while rx.recv().is_ok() {
                let Some(worker) = worker.upgrade() else {
                    break;
                };
                loop {
                    match worker.step() {
                        Ok(false) => break,
                        Ok(true) => {}
                        Err(e) => {
                            worker.store.lock().unwrap().notice =
                                format!("保存任务失败，队列停止。{e}");
                            break;
                        }
                    }
                }
            }
        });
        state
    }
    pub fn search(&self, raw: String, items: String) -> Res<(String, PathBuf, Vec<Video>)> {
        let author = author_slug(&raw)?;
        let range = range(&items)?;
        let config = {
            let mut db = self.store.lock().unwrap();
            db.preview = None;
            db.config.clone()
        };
        let dir = Path::new(&config.root).join(format!("author_{author}"));
        let list = engine::preview(&config, &author, &range, routes(&raw), &dir, || {
            self.cancel.load(Ordering::SeqCst)
        })?;
        let result = (author, dir, list);
        self.store.lock().unwrap().preview = Some(result.clone());
        Ok(result)
    }
    fn step(&self) -> Res<bool> {
        let (mut job, config) = {
            let mut db = self.store.lock().unwrap();
            if self.closing.load(Ordering::SeqCst) {
                return Ok(false);
            }
            let Some(mut j) = db.jobs.iter().find(|j| j.status == "queued").cloned() else {
                return Ok(false);
            };
            j.status = "running".into();
            db.progress.clear();
            db.update(j.clone())?;
            (j, db.config.clone())
        };
        let id = job.key;
        let result = engine::download(
            &config,
            &mut job,
            || {
                let db = self.store.lock().unwrap();
                self.closing.load(Ordering::SeqCst)
                    || !db
                        .jobs
                        .iter()
                        .rev()
                        .any(|j| j.key == id && j.status == "running")
            },
            |p| self.store.lock().unwrap().progress = p,
        );
        let dir = job.dir.clone();
        let rows = {
            let mut db = self.store.lock().unwrap();
            if let Err(e) = result {
                match db
                    .jobs
                    .iter()
                    .find(|j| j.key == id)
                    .map(|j| j.status.as_str())
                {
                    Some("pausing") => job.status = "paused".into(),
                    Some("canceling") => job.status = "canceled".into(),
                    _ if self.closing.load(Ordering::SeqCst) => job.status = "paused".into(),
                    _ => {
                        job.status = "failed".into();
                        job.error = e.to_string()
                    }
                }
            }
            db.progress.clear();
            let done = job.done();
            db.update(job)?;
            if !done {
                return Ok(true);
            }
            db.completed(&dir)
        };
        if let Err(e) = export(&dir, rows) {
            self.store.lock().unwrap().notice =
                format!("视频已保存，导出失败。请关闭占用的文件后在作者管理中重试。{e}");
        }
        Ok(true)
    }
}

fn safe_cell(s: &str) -> String {
    if s.trim_start().starts_with(['=', '+', '-', '@']) {
        format!("'{s}")
    } else {
        s.to_string()
    }
}
pub fn export(dir: &Path, rows: Vec<Video>) -> Res<()> {
    if rows.is_empty() {
        return Err("该作者还没有已完成的记录".into());
    }
    let mut csv_file = tempfile::NamedTempFile::new_in(dir)?;
    csv_file.write_all(&[0xef, 0xbb, 0xbf])?;
    let mut out = csv::Writer::from_writer(csv_file.as_file_mut());
    out.write_record(["id", "作者", "标题", "时长", "标签"])?;
    let mut records = vec![];
    for v in rows {
        out.write_record([
            format!("[{}]", v.id),
            safe_cell(&v.uploader),
            safe_cell(&v.title),
            v.duration.clone(),
            String::new(),
        ])?;
        records.push(serde_json::json!({"id":v.id,"作者":v.uploader,"标题":v.title,"时长":v.duration,"文件":v.existing}));
    }
    out.flush()?;
    drop(out);
    let mut json = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer_pretty(json.as_file_mut(), &records)?;
    json.persist(dir.join("pornhub-download-desktop.json"))?;
    csv_file.persist(dir.join("pornhub-download-desktop.csv"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    #[test]
    fn queue_restart_and_export() -> Res<()> {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path().to_owned();
        let mut db = Store::open(Connection::open_in_memory()?, dir.clone())?;
        let v = Video {
            id: "123".into(),
            title: "=1,2 \"行\"\n下一行".into(),
            ..Default::default()
        };
        db.preview = Some(("alice".into(), dir.clone(), vec![v.clone()]));
        assert!(db.add(vec!["123".into(), "invalid".into()]).is_err());
        assert_eq!(db.add(vec!["123".into(), "123".into()])?, 1);
        assert!(db.add(vec!["123".into()]).is_err());
        db.action(1, "pause")?;
        db.action(1, "cancel")?;
        db.action(1, "resume")?;
        let mut db = Store::open(db.db, dir.clone())?;
        assert_eq!(db.jobs[0].status, "paused");
        db.action(1, "resume")?;
        let app = AppState::start(db);
        fs::write(dir.join("[123] [abc].mp4"), b"video")?;
        fs::write(dir.join("vedio_info.csv"), "user tags")?;
        assert!(app.step()?);
        assert_eq!(app.store.lock().unwrap().jobs[0].status, "skipped");
        assert_eq!(fs::read_to_string(dir.join("vedio_info.csv"))?, "user tags");
        let mut csv = csv::Reader::from_path(dir.join("pornhub-download-desktop.csv"))?;
        assert_eq!(
            csv.records().next().unwrap()?.get(2),
            Some(format!("'{}", v.title).as_str())
        );
        let val: serde_json::Value =
            serde_json::from_slice(&fs::read(dir.join("pornhub-download-desktop.json"))?)?;
        assert_eq!(val[0]["标题"], v.title);
        Ok(())
    }
}
