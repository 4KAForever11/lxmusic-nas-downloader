use crate::*;
use windows::{
    Foundation::{TimeSpan, TypedEventHandler, Uri},
    Media::{Core::MediaSource, Playback::*},
    core::HSTRING,
};

pub fn init() {
    unsafe {
        let _ = windows::Win32::System::WinRT::RoInitialize(
            windows::Win32::System::WinRT::RO_INIT_SINGLETHREADED,
        );
    }
}
pub struct Audio {
    pub player: MediaPlayer,
    pub ended: Arc<AtomicBool>,
    pub failed: Arc<AtomicBool>,
    pub opened: Instant,
}
impl Audio {
    pub fn new(url: &str, volume: f64) -> Result<Self> {
        let player = MediaPlayer::new()?;
        let ended = Arc::new(AtomicBool::new(false));
        let failed = Arc::new(AtomicBool::new(false));
        let flag = ended.clone();
        player.MediaEnded(&TypedEventHandler::new(move |_, _| {
            flag.store(true, Ordering::Release);
            Ok(())
        }))?;
        let flag = failed.clone();
        player.MediaFailed(&TypedEventHandler::new(move |_, _| {
            flag.store(true, Ordering::Release);
            Ok(())
        }))?;
        player.SetVolume(volume)?;
        let source = MediaSource::CreateFromUri(&Uri::CreateUri(&HSTRING::from(url))?)?;
        player.SetSource(&source)?;
        player.Play()?;
        Ok(Self {
            player,
            ended,
            failed,
            opened: Instant::now(),
        })
    }
    pub fn time(&self) -> (f64, f64) {
        let Ok(s) = self.player.PlaybackSession() else {
            return (0., 0.);
        };
        (
            s.Position().unwrap_or_default().Duration as f64 / 1e7,
            s.NaturalDuration().unwrap_or_default().Duration as f64 / 1e7,
        )
    }
    pub fn seek(&self, t: f64) -> Result<()> {
        self.player.PlaybackSession()?.SetPosition(TimeSpan {
            Duration: (t * 1e7) as i64,
        })?;
        Ok(())
    }
    pub fn playing(&self) -> bool {
        self.player
            .PlaybackSession()
            .and_then(|s| s.PlaybackState())
            .is_ok_and(|s| s == MediaPlaybackState::Playing)
    }
}
impl Drop for Audio {
    fn drop(&mut self) {
        let _ = self.player.Pause();
        let _ = self.player.Close();
    }
}

pub fn transfer(
    url: &str,
    dir: &Path,
    song: &Song,
    stop: &AtomicBool,
    progress: &dyn Fn(u64),
) -> Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let mut res = client()
        .get(http_url(url)?)
        .timeout(Duration::from_secs(600))
        .send()?
        .error_for_status()?;
    let kind = res
        .headers()
        .get("content-type")
        .and_then(|s| s.to_str().ok())
        .unwrap_or("");
    ensure!(
        !kind.starts_with("text/") && !kind.contains("json"),
        "音源未返回音频"
    );
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    let len = res.content_length().unwrap_or_default();
    let mut n = 0;
    let mut buf = [0; 65536];
    let mut last = 101;
    let mut ext = if song.quality.starts_with("flac") {
        "flac"
    } else {
        "mp3"
    };
    loop {
        ensure!(!stop.load(Ordering::Relaxed), "已取消");
        let count = res.read(&mut buf)?;
        if count == 0 {
            break;
        }
        if n == 0 {
            if buf.starts_with(b"fLaC") {
                ext = "flac"
            } else if buf.starts_with(b"RIFF") {
                ext = "wav"
            } else if &buf[4..8] == b"ftyp" {
                ext = "m4a"
            } else if buf.starts_with(b"ID3") {
                ext = "mp3"
            }
        }
        file.write_all(&buf[..count])?;
        n += count as u64;
        let percent = (n * 100).checked_div(len).unwrap_or(0).min(99);
        if last != percent {
            progress(percent);
            last = percent
        }
    }
    ensure!(n > 0 && (len == 0 || n == len), "音频传输不完整");
    file.as_file().sync_all()?;
    let raw = if song.singer().is_empty() {
        song.name().to_owned()
    } else {
        format!("{} - {}", song.singer(), song.name())
    };
    let clean: String = raw
        .chars()
        .map(|c| {
            if c.is_control() || "\\/:*?\"<>|".contains(c) {
                '_'
            } else {
                c
            }
        })
        .take(105)
        .collect();
    let clean = clean.trim_matches([' ', '.']);
    let base = if clean.is_empty() {
        "未命名歌曲"
    } else {
        clean
    };
    for i in 0..10000 {
        let name = if i == 0 {
            format!("{base}.{ext}")
        } else {
            format!("{base} ({i}).{ext}")
        };
        let dest = dir.join(name);
        match file.persist_noclobber(&dest) {
            Ok(_) => return Ok(dest),
            Err(e) if e.error.kind() == std::io::ErrorKind::AlreadyExists => file = e.file,
            Err(e) => return Err(e.error.into()),
        }
    }
    bail!("文件名重复")
}
pub fn download(
    song: &Song,
    sources: &[Source],
    dir: &Path,
    stop: Arc<AtomicBool>,
    progress: &dyn Fn(u64),
) -> Result<PathBuf> {
    let mut start = 0;
    for _ in 0..3 {
        let (url, next, _) = runtime::resolve(song, sources, start, stop.clone())?;
        match transfer(&url, dir, song, &stop, progress) {
            Ok(path) => return Ok(path),
            Err(_) if stop.load(Ordering::Relaxed) => bail!("已取消"),
            Err(_) => start = next,
        }
    }
    bail!("下载失败，请检查音源和保存位置")
}
