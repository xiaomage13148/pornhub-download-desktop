use crate::model::*;
use serde_json::Value;
use std::{
    fs,
    io::{BufRead, BufReader},
    os::windows::{
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::Duration,
};
use windows_sys::Win32::System::{JobObjects::*, Threading::CREATE_NO_WINDOW};

// Dropping the only job handle also closes FFmpeg and any external downloader.
fn contain(child: &Child) -> Res<OwnedHandle> {
    unsafe {
        let raw = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if raw.is_null() {
            return Err(std::io::Error::last_os_error().into());
        }
        let job = OwnedHandle::from_raw_handle(raw);
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if SetInformationJobObject(
            raw,
            JobObjectExtendedLimitInformation,
            (&info as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
            std::mem::size_of_val(&info) as u32,
        ) == 0
            || AssignProcessToJobObject(raw, child.as_raw_handle()) == 0
        {
            return Err(std::io::Error::last_os_error().into());
        }
        Ok(job)
    }
}
struct Engine {
    command: Command,
    _cookie: Option<tempfile::NamedTempFile>,
}
impl Engine {
    fn new(settings: &Settings) -> Res<Self> {
        settings.check()?;
        let tools = settings.tools();
        let mut command = Command::new(
            tools
                .engine
                .ok_or("未找到 yt-dlp.exe，请在设置里指定路径")?,
        );
        command.args([
            "--ignore-config",
            "--no-plugin-dirs",
            "--no-cache-dir",
            "--encoding",
            "utf-8",
            "--no-color",
            "--socket-timeout",
            "30",
            "--retries",
            "3",
            "--extractor-retries",
            "2",
        ]);
        if !settings.proxy.is_empty() {
            command.arg("--proxy").arg(&settings.proxy);
        }
        let cookie = if !settings.cookies.is_empty() {
            let file = tempfile::Builder::new().suffix(".txt").tempfile()?;
            fs::copy(&settings.cookies, file.path())?;
            command.arg("--cookies").arg(file.path());
            Some(file)
        } else {
            None
        };
        if let Some(path) = tools.ffmpeg {
            command.arg("--ffmpeg-location").arg(path);
        }
        Ok(Self {
            command,
            _cookie: cookie,
        })
    }
    fn run(
        &mut self,
        stop: impl Fn() -> bool,
        progress: impl Fn(String) + Send,
    ) -> Res<Vec<String>> {
        if stop() {
            return Err("已停止".into());
        }
        let mut child = self
            .command
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let guard = contain(&child).inspect_err(|_| {
            let _ = child.kill();
            let _ = child.wait();
        })?;
        let out = child.stdout.take().unwrap();
        let err = child.stderr.take().unwrap();
        thread::scope(|s| {
            let reader = s.spawn(move || {
                let mut data = vec![];
                for line in BufReader::new(out).lines().map_while(Result::ok) {
                    if let Some(p) = line.strip_prefix("PROGRESS ") {
                        progress(p.trim().to_owned())
                    } else if !line.trim().is_empty() {
                        data.push(line)
                    }
                }
                data
            });
            let errors = s.spawn(move || {
                BufReader::new(err)
                    .lines()
                    .map_while(Result::ok)
                    .filter(|l| !l.trim().is_empty())
                    .last()
                    .unwrap_or_default()
            });
            let status = loop {
                if let Some(status) = child.try_wait()? {
                    break status;
                }
                if stop() {
                    drop(guard);
                    let _ = child.wait();
                    return Err("已停止".into());
                }
                thread::sleep(Duration::from_millis(120));
            };
            drop(guard);
            let data = reader.join().map_err(|_| "读取下载器输出失败")?;
            let error = errors.join().map_err(|_| "读取错误日志失败")?;
            if !status.success() {
                let msg = if error.to_lowercase().contains("cookie") {
                    "请检查 Cookie 文件格式、有效期及访问权限".into()
                } else {
                    error
                        .split_whitespace()
                        .map(|s| if s.contains("://") { "[地址]" } else { s })
                        .collect::<Vec<_>>()
                        .join(" ")
                        .chars()
                        .take(400)
                        .collect::<String>()
                };
                return Err(format!("yt-dlp ({status}) {msg}").into());
            }
            Ok(data)
        })
    }
}
fn prepare_preview(engine: &mut Engine, items: &str) {
    engine.command.args([
        "--flat-playlist",
        "--playlist-items",
        items,
        "--simulate",
        "--print",
        "%(.{id,title,playlist_index,duration_string,uploader,url})j",
    ]);
}
pub fn preview(
    settings: &Settings,
    author: &str,
    items: &str,
    routes: &[&str],
    dir: &Path,
    stop: impl Fn() -> bool,
) -> Res<Vec<Video>> {
    let mut messages = vec![];
    for route in routes {
        if stop() {
            return Err("已取消解析".into());
        }
        let mut engine = Engine::new(settings)?;
        prepare_preview(&mut engine, items);
        engine
            .command
            .arg(format!("https://cn.pornhub.com/{route}/{author}/videos"));
        let result = engine
            .run(&stop, |_| {})
            .and_then(|rows| videos(&rows, dir));
        if stop() {
            return Err("已取消解析".into());
        }
        match result {
            Ok(v) if !v.is_empty() => return Ok(v),
            Ok(_) => messages.push(format!("{route} 未在指定范围找到条目")),
            Err(e) => messages.push(format!("{route} · {e}")),
        }
    }
    Err(messages.join("\n").into())
}

fn prepare(engine: &mut Engine, job: &Job, ffmpeg: bool) {
    let ceiling = match job.quality.as_str() {
        "1080" | "720" | "480" => format!("[height<={}]", job.quality),
        _ => String::new(),
    };
    let format = if ffmpeg {
        format!("bestvideo{ceiling}+bestaudio/best{ceiling}")
    } else {
        format!("best{ceiling}")
    };
    engine.command.args(["--no-playlist","--no-simulate","--windows-filenames","--continue","--no-overwrites","--progress","--newline","--progress-delta","0.4",
        "--progress-template","download:PROGRESS %(progress._percent_str)s | %(progress._speed_str)s | %(progress._eta_str)s",
        "--print","after_move:RESULT %(.{id,title,filepath,duration_string,uploader})j",
        "-f",&format,"--merge-output-format","mp4/mkv","-P"]).arg(&job.dir)
        .args(["-o","[%(id)s] [%(uploader|未知作者).32s] [%(title).90s] [%(duration_string|未知时长)s].%(ext)s"]);
}
fn final_file(job: &mut Job, lines: Vec<String>) -> Res<PathBuf> {
    let line = lines
        .iter()
        .find_map(|l| l.strip_prefix("RESULT "))
        .ok_or("未收到下载成品信息")?;
    let v: Value = serde_json::from_str(line)?;
    if v["id"].as_str() != Some(&job.video.id) {
        return Err("返回的视频 ID 与请求不一致".into());
    }
    let path = PathBuf::from(v["filepath"].as_str().ok_or("没有成品路径")?);
    if !path.is_file()
        || path.metadata()?.len() == 0
        || path.parent().map(fs::canonicalize).transpose()? != Some(job.dir.canonicalize()?)
    {
        return Err("成品为空、缺失或不在目标目录".into());
    }
    for (key, field) in [
        ("title", &mut job.video.title),
        ("duration_string", &mut job.video.duration),
        ("uploader", &mut job.video.uploader),
    ] {
        if let Some(s) = v[key].as_str().filter(|s| !s.is_empty()) {
            *field = s.into()
        }
    }
    Ok(path)
}
pub fn download(
    settings: &Settings,
    job: &mut Job,
    stop: impl Fn() -> bool,
    progress: impl Fn(String) + Send,
) -> Res<()> {
    fs::create_dir_all(&job.dir)?;
    if let Some(existing) = files(&job.dir)?.remove(&job.video.id) {
        job.video.existing = Some(existing);
        job.status = "skipped".into();
        return Ok(());
    }
    let mut engine = Engine::new(settings)?;
    prepare(&mut engine, job, settings.tools().ffmpeg.is_some());
    engine.command.arg(format!(
        "https://cn.pornhub.com/view_video.php?viewkey={}",
        job.video.id
    ));
    let lines = engine.run(stop, progress)?;
    job.video.existing = Some(final_file(job, lines)?);
    job.status = "done".into();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    #[test]
    fn flat_playlist() -> Res<()> {
        let dir = tempfile::tempdir()?;
        let settings = Settings {
            root: dir.path().to_string_lossy().into_owned(),
            ..Default::default()
        };
        if settings.tools().engine.is_none() {
            return Ok(());
        }
        let data = dir.path().join("list.json");
        let entries: Vec<_> = (1..=20)
            .map(|i| {
                serde_json::json!({
                    "_type":"url","ie_key":"Generic","title":format!("测试 {i}"),
                    "url":format!("file:///offline.mp4?viewkey=sample{i}")
                })
            })
            .collect();
        fs::write(&data,serde_json::json!({"_type":"playlist","id":"abc","title":"samples","entries":entries,"extractor":"generic","extractor_key":"Generic"}).to_string())?;
        let mut e = Engine::new(&settings)?;
        prepare_preview(&mut e, "1-5,10-15,20");
        e.command
            .args(["--no-clean-info-json", "--load-info-json"])
            .arg(data);
        let lines = e.run(|| false, |_| {})?;
        let rows = videos(&lines, dir.path())?;
        assert_eq!(rows.len(), 12, "{lines:?}");
        assert_eq!(rows[5].index, 10);
        assert_eq!(rows[5].id, "sample10");
        assert_eq!(rows[5].title, "测试 10");
        Ok(())
    }
    #[test]
    fn stop_child() -> Res<()> {
        let settings = Settings {
            root: std::env::temp_dir().to_string_lossy().into_owned(),
            ..Default::default()
        };
        if settings.tools().engine.is_none() {
            return Ok(());
        }
        let mut e = Engine::new(&settings)?;
        e.command.arg("--version");
        let flag = std::cell::Cell::new(false);
        let r = e.run(|| flag.replace(true), |_| {});
        assert_eq!(r.unwrap_err().to_string(), "已停止");
        Ok(())
    }
    #[test]
    fn local_engine() -> Res<()> {
        let settings = Settings {
            root: std::env::temp_dir().to_string_lossy().into_owned(),
            ..Default::default()
        };
        if settings.tools().engine.is_none() || settings.tools().ffmpeg.is_none() {
            eprintln!("跳过离线样片，缺少本地工具");
            return Ok(());
        }
        let work = tempfile::tempdir()?;
        let input = work.path().join("test.mp4");
        assert!(Command::new(settings.tools().ffmpeg.unwrap())
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=size=320x180:rate=12:duration=1",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:duration=1",
                "-c:v",
                "mpeg4",
                "-c:a",
                "aac"
            ])
            .arg(&input)
            .status()?
            .success());
        let fixture = work.path().join("fixture.json");
        let uri = url::Url::from_file_path(&input).unwrap();
        let title = "样例, 100% || \"A\"";
        fs::write(&fixture,serde_json::json!({"id":"abc","title":title,"uploader":"作者","url":uri.as_str(),"webpage_url":uri.as_str(),"ext":"mp4","extractor":"generic","extractor_key":"Generic"}).to_string())?;
        let mut job = Job {
            key: 1,
            dir: work.path().join("中文 目录"),
            video: Video {
                id: "abc".into(),
                ..Default::default()
            },
            author: "abc".into(),
            status: "running".into(),
            created: 0,
            error: String::new(),
            quality: "best".into(),
        };
        let mut e = Engine::new(&settings)?;
        prepare(&mut e, &job, true);
        e.command
            .args([
                "--enable-file-urls",
                "--no-clean-info-json",
                "--load-info-json",
            ])
            .arg(fixture);
        let updates = Mutex::new(vec![]);
        let lines = e.run(|| false, |s| updates.lock().unwrap().push(s))?;
        assert!(!updates.lock().unwrap().is_empty());
        let path = final_file(&mut job, lines)?;
        assert_eq!(job.video.title, title);
        assert_eq!(fs::read(input)?, fs::read(&path)?);
        assert_eq!(files(&job.dir)?.get("abc"), Some(&path));
        download(&settings, &mut job, || true, |_| {})?;
        assert_eq!(job.status, "skipped");
        Ok(())
    }
}
