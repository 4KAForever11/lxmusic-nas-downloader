use crate::*;
use sha2::{Digest, Sha256};
pub const REPO: &str = "4KAForever11/lxmusic-nas-downloader";
pub const HOME: &str = "https://github.com/4KAForever11/lxmusic-nas-downloader";
pub const VER: &str = env!("CARGO_PKG_VERSION");
fn get(url: &str) -> Result<String> {
    let mut s = String::new();
    client()
        .get(url)
        .send()?
        .error_for_status()?
        .take(MAX + 1)
        .read_to_string(&mut s)?;
    ensure!(s.len() <= MAX as usize, "响应过大");
    Ok(s)
}
fn latest(tree: &Value, sha: &Value) -> Result<(u32, String)> {
    let hash = txt(sha);
    ensure!(
        hash.len() == 40 && hash.bytes().all(|b| b.is_ascii_hexdigit()),
        "提交信息无效"
    );
    let n = rows(tree)
        .iter()
        .filter(|v| v["type"] == "blob" || v["contentType"] == "file")
        .filter_map(|x| {
            x["path"]
                .as_str()?
                .strip_prefix("lx-music-source-v")?
                .strip_suffix(".js")?
                .parse::<u32>()
                .ok()
        })
        .max()
        .context("没有可更新音源")?;
    Ok((n, hash))
}
pub fn check_source() -> Result<(u32, String)> {
    if let Ok(html) = get(&format!("{HOME}/tree/main")) {
        for capture in
            regex::Regex::new(r#"(?s)<script[^>]*type="application/json"[^>]*>(.*?)</script>"#)?
                .captures_iter(&html)
        {
            if let Ok(v) = serde_json::from_str::<Value>(&capture[1]) {
                let r = &v["payload"]["codeViewTreeRoute"];
                if let Ok(found) = latest(&r["tree"]["items"], &r["refInfo"]["currentOid"]) {
                    return Ok(found);
                }
            }
        }
    }
    // A Git tree SHA is not a commit. Resolve the branch before using raw URLs.
    let commit =
        request_json(client().get(format!("https://api.github.com/repos/{REPO}/commits/main")))?;
    let hash = &commit["sha"];
    let v = request_json(client().get(format!(
        "https://api.github.com/repos/{REPO}/git/trees/{}",
        txt(hash)
    )))?;
    latest(&v["tree"], hash)
}
pub fn fetch_source(n: u32, sha: &str) -> Result<Source> {
    ensure!(
        sha.len() == 40 && sha.bytes().all(|b| b.is_ascii_hexdigit()),
        "提交信息无效"
    );
    let file = format!("lx-music-source-v{n}.js");
    let primary = format!("https://raw.githubusercontent.com/{REPO}/{sha}/{file}");
    get(&primary)
        .and_then(|code| validate_source(n, code))
        .or_else(|_| {
            let url = format!("https://api.github.com/repos/{REPO}/contents/{file}?ref={sha}");
            let mut code = String::new();
            client()
                .get(url)
                .header("Accept", "application/vnd.github.raw+json")
                .send()?
                .error_for_status()?
                .take(MAX + 1)
                .read_to_string(&mut code)?;
            validate_source(n, code)
        })
}
fn validate_source(n: u32, code: String) -> Result<Source> {
    let src = Source::new(&format!("bundled-lx-v{n}"), code)?;
    ensure!(
        src.meta["version"]
            .as_str()
            .and_then(|v| v.parse::<u32>().ok())
            == Some(n),
        "音源版本不匹配"
    );
    Ok(src)
}
#[derive(Clone)]
pub struct Release {
    pub tag: String,
    pub url: String,
    pub hash: String,
    pub size: u64,
}
fn version(tag: &str) -> Result<Vec<u32>> {
    let v = tag
        .trim_start_matches('v')
        .split('.')
        .map(str::parse::<u32>)
        .collect::<std::result::Result<Vec<_>, _>>()?;
    ensure!(v.len() == 3, "版本格式无效");
    Ok(v)
}
fn parse(v: Value) -> Result<Option<Release>> {
    let tag = txt(&v["tag_name"]);
    if version(&tag)? <= version(VER)? {
        return Ok(None);
    }
    let name = format!(
        "Luoxue-Music-Rust-{}-Portable.exe",
        tag.trim_start_matches('v')
    );
    let url = format!("{HOME}/releases/download/{tag}/{name}");
    let Some(a) = rows(&v["assets"]).iter().find(|a| {
        a["name"] == name && a["browser_download_url"] == url && a["state"] == "uploaded"
    }) else {
        bail!("发行版缺少可验证的 Rust 更新包");
    };
    let hash = txt(&a["digest"])
        .strip_prefix("sha256:")
        .unwrap_or("")
        .to_lowercase();
    let size = a["size"].as_u64().unwrap_or(0);
    ensure!(
        hash.len() == 64
            && hash.bytes().all(|c| c.is_ascii_hexdigit())
            && (1..=250_000_000).contains(&size),
        "更新清单无效"
    );
    Ok(Some(Release {
        url,
        tag,
        hash,
        size,
    }))
}
pub fn check() -> Result<Option<Release>> {
    if let Ok(v) =
        request_json(client().get(format!("{HOME}/releases/latest/download/update.json")))
        && v["schema"] == 1
        && let Ok(release) = parse(v)
    {
        return Ok(release);
    }
    parse(request_json(client().get(format!(
        "https://api.github.com/repos/{REPO}/releases/latest"
    )))?)
}
fn verify(path: &Path, r: &Release) -> Result<()> {
    let mut file = fs::File::open(path)?;
    ensure!(file.metadata()?.len() == r.size, "更新文件大小不符");
    let mut hash = Sha256::new();
    std::io::copy(&mut file, &mut hash)?;
    ensure!(
        format!("{:x}", hash.finalize()) == r.hash,
        "更新文件校验失败"
    );
    Ok(())
}
fn download_url(r: &Release, proxy: bool) -> String {
    if proxy {
        format!("https://gh-proxy.gdpicp.top/{}", r.url)
    } else {
        r.url.clone()
    }
}
pub fn download(r: &Release, proxy: bool, progress: impl Fn(u64)) -> Result<PathBuf> {
    let dir = root().join("updates");
    fs::create_dir_all(&dir)?;
    let mut f = tempfile::NamedTempFile::new_in(&dir)?;
    let mut res = client()
        .get(download_url(r, proxy))
        .timeout(Duration::from_secs(600))
        .send()?
        .error_for_status()?
        .take(r.size + 1);
    let mut n = 0;
    let mut buf = [0; 65536];
    loop {
        let count = res.read(&mut buf)?;
        if count == 0 {
            break;
        }
        f.write_all(&buf[..count])?;
        n += count as u64;
        progress(n * 100 / r.size)
    }
    verify(f.path(), r)?;
    let path = dir.join(format!("{}-{}.exe", r.tag, rand::random::<u64>()));
    f.persist(&path)?;
    Ok(path)
}
pub fn install(p: &Path, r: &Release) -> Result<()> {
    verify(p, r)?;
    std::process::Command::new(p)
        .arg("--replace")
        .arg(std::env::current_exe()?)
        .spawn()?;
    Ok(())
}
pub fn replace(path: &Path) -> Result<()> {
    let exe = std::env::current_exe()?;
    ensure!(
        exe.starts_with(root().join("updates"))
            && path.is_absolute()
            && path
                .extension()
                .is_some_and(|v| v.eq_ignore_ascii_case("exe")),
        "更新位置无效"
    );
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().context("目标目录不可用")?)?;
    std::io::copy(&mut fs::File::open(exe)?, &mut tmp)?;
    tmp.as_file().sync_all()?;
    let mut temp = tmp.into_temp_path();
    for _ in 0..80 {
        match temp.persist(path) {
            Ok(()) => {
                std::process::Command::new(path).spawn()?;
                return Ok(());
            }
            Err(e) => temp = e.path,
        }
        thread::sleep(Duration::from_millis(150))
    }
    bail!("无法替换程序，请检查目录权限")
}
#[test]
fn update_checks() -> Result<()> {
    assert!(parse(json!({"tag_name":"v0.9.0"}))?.is_none());
    let f = tempfile::NamedTempFile::new()?;
    fs::write(f.path(), b"package")?;
    assert!(parse(json!({"tag_name":format!("v{VER}")}))?.is_none());
    let name = "Luoxue-Music-Rust-2.0.0-Portable.exe";
    let r=parse(json!({"tag_name":"v2.0.0","assets":[{"name":name,"state":"uploaded","browser_download_url":format!("{HOME}/releases/download/v2.0.0/{name}"),"size":7,"digest":format!("sha256:{:x}",Sha256::digest(b"package"))}]}))?.unwrap();
    assert_eq!(download_url(&r, false), r.url);
    assert_eq!(
        download_url(&r, true),
        format!("https://gh-proxy.gdpicp.top/{HOME}/releases/download/v2.0.0/{name}")
    );
    verify(f.path(), &r)?;
    fs::write(f.path(), b"changed")?;
    assert!(verify(f.path(), &r).is_err());
    Ok(())
}
#[test]
fn source_versions() -> Result<()> {
    let h = "a".repeat(40);
    let items = json!([{"type":"blob","path":"lx-music-source-v9.js"},{"type":"blob","path":"lx-music-source-v10.js"},{"type":"tree","path":"lx-music-source-v99.js"}]);
    assert_eq!(latest(&items, &json!(h))?, (10, h));
    assert!(validate_source(10, SEED.into()).is_err());
    assert!(validate_source(9, "<html>error</html>".into()).is_err());
    Ok(())
}
#[test]
#[ignore]
fn live_update() -> Result<()> {
    let _ = check()?;
    let (n, h) = check_source()?;
    assert!(n >= 9);
    fetch_source(n, &h)?;
    Ok(())
}
