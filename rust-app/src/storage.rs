use crate::*;
use windows::{
    Win32::{
        Foundation::{HLOCAL, LocalFree},
        Security::Cryptography::*,
    },
    core::PCWSTR,
};

pub const SEED: &str = include_str!("../../lx-music-source-v9.js");
pub const MAX: u64 = 5 * 1024 * 1024;
pub fn root() -> PathBuf {
    dirs::data_dir().unwrap().join("Luoxue-Rust")
}
fn legacy() -> PathBuf {
    dirs::data_dir().unwrap().join("lxmusic-nas-downloader")
}
pub fn save(path: &Path, bytes: &[u8]) -> Result<()> {
    let dir = path.parent().context("无效目录")?;
    fs::create_dir_all(dir)?;
    let mut f = tempfile::NamedTempFile::new_in(dir)?;
    f.write_all(bytes)?;
    f.as_file().sync_all()?;
    f.persist(path)?;
    Ok(())
}
pub fn protect(data: &[u8], encrypt: bool) -> Result<Vec<u8>> {
    let src = CRYPT_INTEGER_BLOB {
        cbData: data.len().try_into()?,
        pbData: data.as_ptr().cast_mut(),
    };
    let mut out = CRYPT_INTEGER_BLOB::default();
    // DPAPI allocates the output using LocalAlloc. Copy before releasing its buffer.
    unsafe {
        if encrypt {
            CryptProtectData(&src, PCWSTR::null(), None, None, None, 1, &mut out)?
        } else {
            CryptUnprotectData(&src, None, None, None, None, 1, &mut out)?
        }
        let bytes = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(out.pbData.cast())));
        Ok(bytes)
    }
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub api_base: String,
    pub token: String,
    pub remote_dir: String,
    pub location: PathBuf,
    pub light: bool,
    pub update_proxy: bool,
    pub volume: f64,
    pub selected: String,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            api_base: String::new(),
            token: String::new(),
            remote_dir: "/vol1/music/下载".into(),
            location: dirs::download_dir()
                .unwrap_or_else(root)
                .join("洛雪音乐下载器"),
            light: false,
            update_proxy: false,
            volume: 0.7,
            selected: "bundled-lx-v9".into(),
        }
    }
}
impl Settings {
    pub fn load() -> Result<Self> {
        let new = root().join("settings.enc");
        if new.exists() {
            return Ok(serde_json::from_slice(&protect(&fs::read(new)?, false)?)?);
        }
        let old = legacy().join("fnos-settings.enc");
        let mut s: Self = if old.exists() {
            serde_json::from_slice(&legacy_settings(&old)?)?
        } else {
            Self::default()
        };
        if s.api_base.ends_with(":5666") {
            s.api_base = s.api_base.replace(":5666", ":9932")
        }
        if let Ok(v) = read_json(&legacy().join("download-location.json")) {
            let p = PathBuf::from(txt(&v["path"]));
            if p.is_absolute() && p.is_dir() {
                s.location = p
            }
        }
        Ok(s)
    }
    pub fn store(&self) -> Result<()> {
        save(
            &root().join("settings.enc"),
            &protect(&serde_json::to_vec(self)?, true)?,
        )
    }
    pub fn validate(&mut self) -> Result<()> {
        self.api_base = self.api_base.trim().trim_end_matches('/').into();
        let u = http_url(&self.api_base)?;
        ensure!(
            u.query().is_none() && u.fragment().is_none(),
            "地址不能有参数"
        );
        self.token = self.token.trim().into();
        ensure!(!self.token.is_empty(), "请输入 FNOS-API Token");
        self.remote_dir = format!("/{}", self.remote_dir.trim().trim_matches('/'));
        ensure!(
            self.remote_dir.len() > 1
                && !self.remote_dir.split('/').any(|s| matches!(s, "." | "..")),
            "请输入有效的 NAS 目录"
        );
        Ok(())
    }
}
pub fn read_json(p: &Path) -> Result<Value> {
    Ok(serde_json::from_slice(&fs::read(p)?)?)
}
#[derive(Clone)]
pub struct Source {
    pub id: String,
    pub meta: Value,
    pub code: Arc<String>,
}
fn safe(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}
impl Source {
    pub fn new(id: &str, code: String) -> Result<Self> {
        ensure!(
            safe(id) && !code.trim().is_empty() && code.len() <= MAX as usize,
            "音源文件无效或超过 5 MB"
        );
        let header = code
            .trim_start_matches(['\u{feff}', ' ', '\r', '\n', '\t'])
            .strip_prefix("/*")
            .and_then(|s| s.split_once("*/"))
            .map(|p| p.0)
            .unwrap_or("");
        let mut meta = json!({"name":"未命名音源","version":"未标注","description":"","author":""});
        for line in header.lines() {
            let line = line.trim_start_matches(['*', '!', ' ', '\t']);
            if let Some((k, v)) = line
                .strip_prefix('@')
                .and_then(|s| s.split_once(char::is_whitespace))
                && matches!(
                    k,
                    "name" | "author" | "description" | "version" | "homepage"
                )
            {
                meta[k] = json!(v.trim())
            }
        }
        Ok(Self {
            id: id.into(),
            meta,
            code: Arc::new(code),
        })
    }
    pub fn version(&self) -> u32 {
        self.id
            .strip_prefix("bundled-lx-v")
            .and_then(|s| s.parse().ok())
            .unwrap_or(0)
    }
    pub fn write(&self) -> Result<()> {
        let file = root().join("sources").join(format!("{}.js", self.id));
        if file.exists() {
            fs::copy(
                &file,
                file.with_extension(format!("{:016x}.bak", rand::random::<u64>())),
            )?;
        }
        save(&file, self.code.as_bytes())
    }
}
pub fn sources() -> Result<Vec<Source>> {
    let dir = root().join("sources");
    fs::create_dir_all(&dir)?;
    let old = legacy().join("sources");
    if !dir.join("imported").exists() {
        if let Ok(index) = read_json(&old.join("sources.json")) {
            for ent in rows(&index) {
                let id = txt(&ent["id"]);
                let f = format!("{id}.js");
                if safe(&id)
                    && ent["file"] == f
                    && !dir.join(&f).exists()
                    && let Ok(code) = fs::read_to_string(old.join(f))
                    && let Ok(s) = Source::new(&id, code)
                {
                    s.write()?;
                }
            }
        }
        save(&dir.join("imported"), b"1")?;
    }
    let mut out = vec![];
    for entry in fs::read_dir(&dir)? {
        let path = entry?.path();
        if path.extension().is_some_and(|e| e == "js")
            && let Some(id) = path.file_stem().and_then(|s| s.to_str())
            && let Ok(src) = Source::new(id, fs::read_to_string(&path)?)
        {
            out.push(src)
        }
    }
    if !out.iter().any(|s| s.version() >= 9) {
        let seed = Source::new("bundled-lx-v9", SEED.into())?;
        seed.write()?;
        out.push(seed)
    }
    out.sort_by_key(|s| std::cmp::Reverse(s.version()));
    Ok(out)
}

fn legacy_settings(path: &Path) -> Result<Vec<u8>> {
    use base64::{Engine, engine::general_purpose::STANDARD};
    use ring::aead::*;
    let data = fs::read(path)?;
    if !data.starts_with(b"v10") {
        return protect(&data, false);
    }
    ensure!(data.len() >= 31, "旧版配置不完整");
    let state = read_json(&legacy().join("Local State"))?;
    let wrapped = STANDARD.decode(txt(&state["os_crypt"]["encrypted_key"]))?;
    let raw = protect(
        wrapped
            .strip_prefix(b"DPAPI")
            .context("旧版密钥格式不支持")?,
        false,
    )?;
    let key = LessSafeKey::new(
        UnboundKey::new(&AES_256_GCM, &raw).map_err(|_| anyhow!("旧版配置密钥不可用"))?,
    );
    let mut cipher = data[15..].to_vec();
    let nonce = Nonce::assume_unique_for_key(data[3..15].try_into()?);
    Ok(key
        .open_in_place(nonce, Aad::empty(), &mut cipher)
        .map_err(|_| anyhow!("旧版配置校验失败"))?
        .to_vec())
}
