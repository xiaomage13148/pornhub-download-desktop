use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    env, fs,
    path::{Path, PathBuf},
};

pub type Res<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub root: String,
    pub cookies: String,
    pub proxy: String,
    pub engine: String,
    pub ffmpeg: String,
    pub quality: String,
}
#[derive(Serialize)]
pub struct Tools {
    pub engine: Option<PathBuf>,
    pub ffmpeg: Option<PathBuf>,
}

fn binary(setting: &str, name: &str) -> Option<PathBuf> {
    if !setting.is_empty() {
        let path = PathBuf::from(setting);
        return (path.is_absolute()
            && path.is_file()
            && path.file_name()?.to_str()?.eq_ignore_ascii_case(name))
        .then_some(path);
    }
    let folder = env::current_exe().ok()?.parent()?.to_owned();
    let mut dirs = vec![folder.clone(), folder.join("tools")];
    dirs.extend(env::split_paths(&env::var_os("PATH").unwrap_or_default()));
    dirs.into_iter()
        .filter(|p| p.is_absolute())
        .map(|p| p.join(name))
        .find(|p| p.is_file())
}
impl Settings {
    pub fn tools(&self) -> Tools {
        Tools {
            engine: binary(&self.engine, "yt-dlp.exe"),
            ffmpeg: binary(&self.ffmpeg, "ffmpeg.exe"),
        }
    }
    pub fn check(&self) -> Res<()> {
        let root = Path::new(&self.root);
        if !root.is_absolute() || (root.exists() && !root.is_dir()) {
            return Err("请指定有效的绝对目录路径".into());
        }
        if !self.cookies.is_empty() && !Path::new(&self.cookies).is_file() {
            return Err("找不到 Cookie 文件，请重新选择或清空路径".into());
        }
        if !self.proxy.is_empty() {
            let p = url::Url::parse(&self.proxy)
                .map_err(|_| "代理格式应为 http://127.0.0.1:7890 等地址")?;
            if !matches!(p.scheme(), "http" | "https" | "socks5" | "socks5h")
                || p.host().is_none()
                || !p.username().is_empty()
                || p.password().is_some()
                || !matches!(p.path(), "" | "/")
                || p.query().is_some()
                || p.fragment().is_some()
            {
                return Err("请使用不含账号、密码或路径的 HTTP、HTTPS 或 SOCKS5 代理地址".into());
            }
        }
        if !matches!(self.quality.as_str(), "" | "best" | "1080" | "720" | "480") {
            return Err("无效画质".into());
        }
        let t = self.tools();
        if !self.engine.is_empty() && t.engine.is_none() {
            return Err("请选择 yt-dlp.exe".into());
        }
        if !self.ffmpeg.is_empty() && t.ffmpeg.is_none() {
            return Err("请选择 ffmpeg.exe".into());
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Video {
    pub id: String,
    pub title: String,
    pub index: usize,
    pub duration: String,
    pub uploader: String,
    pub existing: Option<PathBuf>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Job {
    pub key: i64,
    pub author: String,
    pub dir: PathBuf,
    pub video: Video,
    pub status: String,
    pub error: String,
    pub created: i64,
    pub quality: String,
}
impl Job {
    pub fn done(&self) -> bool {
        matches!(self.status.as_str(), "done" | "skipped")
    }
    pub fn transition(&mut self, action: &str) -> Res<()> {
        self.status = match (action, self.status.as_str()) {
            ("pause", "queued") => "paused",
            ("pause", "running") => "pausing",
            ("cancel", "queued" | "paused") => "canceled",
            ("cancel", "running" | "pausing") => "canceling",
            ("resume", "paused" | "failed" | "canceled") => "queued",
            _ => return Err("任务状态已变更，请刷新后重试".into()),
        }
        .into();
        self.error.clear();
        Ok(())
    }
}

pub fn valid_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}
pub fn routes(raw: &str) -> &'static [&'static str] {
    // When the caller provided a complete profile, never switch to a namesake.
    match url::Url::parse(raw.trim())
        .ok()
        .and_then(|url| url.path_segments()?.next().map(str::to_owned))
        .as_deref()
    {
        Some("users") => &["users"],
        Some("model") => &["model"],
        _ => &["model", "users"],
    }
}
pub fn author_slug(raw: &str) -> Res<String> {
    let value = raw.trim();
    let slug = if value.starts_with("https://") || value.starts_with("http://") {
        let url = url::Url::parse(value)?;
        let host = url.host_str().unwrap_or("");
        if host != "pornhub.com" && !host.ends_with(".pornhub.com") {
            return Err("请粘贴该站点的作者主页链接".into());
        }
        let parts: Vec<_> = url.path().trim_matches('/').split('/').collect();
        if !matches!(
            parts.as_slice(),
            ["model" | "users", _] | ["model" | "users", _, "videos", ..]
        ) {
            return Err("仅支持 model 或 users 作者页".into());
        }
        parts[1].to_string()
    } else {
        value.to_string()
    };
    if slug.is_empty()
        || slug.len() > 120
        || slug.ends_with('.')
        || slug.starts_with('.')
        || !slug
            .chars()
            .all(|c| c.is_alphanumeric() || "-_.".contains(c))
    {
        return Err("请输入作者主页中的名称，可包含字母、数字、点、短横线和下划线".into());
    }
    Ok(slug)
}
pub fn range(input: &str) -> Res<String> {
    let mut ranges = vec![];
    let number = |n: &str| -> Res<u32> {
        let s = n.trim();
        if s.starts_with('0') || !s.bytes().all(|c| c.is_ascii_digit()) {
            return Err("序号必须为正整数".into());
        }
        s.parse()
            .map_err(|_| "请填写有效序号，例如 1-5,10,20-25".into())
    };
    let mut count = 0u64;
    for pair in input.split([',', '，']) {
        let (a, b) = pair.split_once('-').unwrap_or((pair, pair));
        let (a, b) = (number(a)?, number(b)?);
        if b < a {
            return Err("结束序号不能小于起始序号".into());
        }
        count += u64::from(b - a) + 1;
        if count > 5000 {
            return Err("一次最多预览 5000 条，请分批解析".into());
        }
        ranges.push(if a == b {
            a.to_string()
        } else {
            format!("{a}-{b}")
        });
    }
    Ok(ranges.join(","))
}
pub fn files(dir: &Path) -> Res<HashMap<String, PathBuf>> {
    let mut map = HashMap::new();
    if !dir.exists() {
        return Ok(map);
    }
    for item in fs::read_dir(dir)? {
        let item = item?;
        let name = item.file_name();
        let name = name.to_string_lossy();
        let Some((id, _)) = name.strip_prefix('[').and_then(|s| s.split_once(']')) else {
            continue;
        };
        let path = item.path();
        let ext = path
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase();
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        if !matches!(
            ext.as_str(),
            "mp4" | "webm" | "mkv" | "mov" | "m4v" | "avi" | "flv"
        ) || !stem.ends_with(']')
            || !valid_id(id)
        {
            continue;
        }
        let meta = item.metadata()?;
        if meta.is_file() && meta.len() > 0 {
            map.insert(id.to_string(), path);
        }
    }
    Ok(map)
}

pub fn videos(lines: &[String], dir: &Path) -> Res<Vec<Video>> {
    let map = files(dir)?;
    let mut list = vec![];
    let mut seen = HashSet::new();
    for line in lines {
        let v: serde_json::Value = serde_json::from_str(line)?;
        let field = |name: &str| v[name].as_str().unwrap_or("").to_string();
        // Flat URL entries sometimes carry a viewkey but no explicit id.
        let id = url::Url::parse(&field("url"))
            .ok()
            .and_then(|url| {
                url.query_pairs()
                    .find(|(k, _)| k == "viewkey")
                    .map(|(_, v)| v.into_owned())
            })
            .filter(|s| valid_id(s))
            .unwrap_or_else(|| field("id"));
        if !valid_id(&id) || !seen.insert(id.clone()) {
            continue;
        }
        let index = v["playlist_index"].as_u64().unwrap_or(0) as usize;
        list.push(Video {
            existing: map.get(&id).cloned(),
            id,
            title: field("title"),
            index,
            duration: field("duration_string"),
            uploader: field("uploader"),
        });
    }
    Ok(list)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ranges() {
        assert_eq!(range("1-5， 10-15,20").unwrap(), "1-5,10-15,20");
        assert_eq!(range("5").unwrap(), "5");
        for s in [
            "",
            "0",
            "1-",
            "5-1",
            "1,,2",
            "1,",
            "-2",
            "1-5001",
            "1-2-3",
            "9999999999999",
            "1;calc",
        ] {
            assert!(range(s).is_err(), "{s}")
        }
    }
    #[test]
    fn authors() {
        assert_eq!(
            routes("https://www.pornhub.com/users/name/videos"),
            &["users"]
        );
        assert_eq!(routes("name"), &["model", "users"]);
        assert_eq!(
            author_slug("https://www.pornhub.com/model/a-b/videos?x=2").unwrap(),
            "a-b"
        );
        for a in [
            "../x",
            "..",
            "a\\b",
            "https://example.com/users/a",
            "--x:",
            "*",
            "a.",
            "",
        ] {
            assert!(author_slug(a).is_err())
        }
    }
    #[test]
    fn exact_files_and_preview() {
        let temp = tempfile::tempdir().unwrap();
        for name in ["[123] [ok].mp4", "[12] [ok].f137.mp4", "[1] [ok].mp4.part"] {
            fs::write(temp.path().join(name), b"x").unwrap()
        }
        fs::write(temp.path().join("[0] [empty].mp4"), []).unwrap();
        assert_eq!(files(temp.path()).unwrap().len(), 1);
        let line =
            serde_json::json!({"id":"123","title":"a || b, \"x\"","playlist_index":9}).to_string();
        let list = videos(&[line.clone(), line], temp.path()).unwrap();
        assert_eq!(list.len(), 1);
        assert!(list[0].existing.is_some());
        assert_eq!(list[0].index, 9);
    }
}
