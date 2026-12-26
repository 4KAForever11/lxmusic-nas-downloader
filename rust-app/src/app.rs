use crate::*;
use eframe::egui;
use std::sync::mpsc::{Receiver, Sender, channel};

pub struct Entry {
    pub song: Song,
    pub file: Option<PathBuf>,
    pub sent: bool,
    pub state: String,
    pub error: String,
}
pub struct Playing {
    pub list: Vec<Song>,
    pub index: usize,
    pub queue: bool,
    pub audio: Option<media::Audio>,
    pub stop: Arc<AtomicBool>,
    pub status: String,
    pub paused: bool,
    pub next: usize,
    pub quality: String,
    pub resume: f64,
}
impl Playing {
    pub fn song(&self) -> &Song {
        &self.list[self.index]
    }
}
impl Drop for Playing {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed)
    }
}
type Address = (String, usize, String);
enum Event {
    Found(u64, Result<Results>),
    Resolved(Arc<AtomicBool>, Result<Address>),
    Progress(usize, String),
    Saved(usize, Result<PathBuf>),
    Sent(usize, Result<String>),
    Finished,
    Tested(Result<String>),
    CheckedSource(Result<(u32, String)>),
    UpdatedSource(Result<Source>),
    Checked(Result<Option<update::Release>>),
    Percent(u64),
    Ready(Result<PathBuf>),
}
#[derive(Clone, Copy)]
pub enum Confirm {
    Download,
    Nas,
    Import,
    Install,
    Clear,
}
pub struct App {
    pub settings: Settings,
    pub draft: Settings,
    pub sources: Vec<Source>,
    pub page: usize,
    pub query: String,
    pub provider: usize,
    pub results: Results,
    pub number: u64,
    pub searching: bool,
    pub queue: Vec<Entry>,
    pub playing: Option<Playing>,
    pub muted: bool,
    pub job: Option<Arc<AtomicBool>>,
    pub notice: String,
    pub since: Instant,
    pub connection: String,
    pub checking: bool,
    pub source_msg: String,
    pub candidate: Option<(u32, String)>,
    pub updating_source: bool,
    pub release: Option<update::Release>,
    pub updated: Option<PathBuf>,
    pub updating: bool,
    pub update_msg: String,
    pub confirm: Option<Confirm>,
    pub icons: egui::TextureHandle,
    pub brand: egui::TextureHandle,
    read_error: bool,
    tx: Sender<Event>,
    rx: Receiver<Event>,
    ctx: egui::Context,
    serial: u64,
    previous: Option<(String, String, Instant, Address)>,
    term: String,
}
impl App {
    pub fn new(
        ctx: &egui::Context,
        icons: egui::TextureHandle,
        brand: egui::TextureHandle,
    ) -> Self {
        let (tx, rx) = channel();
        let mut notice = String::new();
        let mut settings = Settings::load().unwrap_or_else(|_| {
            notice = "旧设置读取失败，请在连接设置中重新配置".into();
            Settings::default()
        });
        let read_error = !notice.is_empty();
        let sources = sources().unwrap_or_else(|_| {
            notice = "音源目录读取失败".into();
            vec![Source::new("bundled-lx-v9", SEED.into()).unwrap()]
        });
        if !sources.iter().any(|s| s.id == settings.selected) {
            settings.selected = sources[0].id.clone()
        }
        Self {
            read_error,
            draft: settings.clone(),
            settings,
            sources,
            page: 0,
            query: String::new(),
            provider: 4,
            results: Default::default(),
            number: 1,
            searching: false,
            queue: vec![],
            playing: None,
            muted: false,
            job: None,
            notice,
            since: Instant::now(),
            connection: "尚未检测".into(),
            checking: false,
            source_msg: String::new(),
            candidate: None,
            updating_source: false,
            release: None,
            updated: None,
            updating: false,
            update_msg: String::new(),
            confirm: None,
            icons,
            brand,
            tx,
            rx,
            ctx: ctx.clone(),
            serial: 0,
            previous: None,
            term: String::new(),
        }
    }
    fn spawn(&self, f: impl FnOnce(Sender<Event>) -> Event + Send + 'static) {
        let sender = self.tx.clone();
        let ctx = self.ctx.clone();
        thread::Builder::new()
            .stack_size(8 * 1024 * 1024)
            .spawn(move || {
                let event = f(sender.clone());
                let _ = sender.send(event);
                ctx.request_repaint();
            })
            .expect("无法启动后台任务");
    }
    pub fn notify(&mut self, msg: impl Into<String>) {
        self.notice = msg.into();
        self.since = Instant::now();
        self.ctx.request_repaint_after(Duration::from_secs(5))
    }
    pub fn store(&mut self) {
        if cfg!(test) || self.read_error {
            return;
        }
        if let Err(e) = self.settings.store() {
            self.notify(format!("保存失败 {e}"))
        }
    }
    pub fn clear(&mut self) {
        self.serial += 1;
        self.query.clear();
        self.term.clear();
        self.searching = false;
        self.results = Results::default()
    }
    pub fn find(&mut self, n: u64) {
        if self.query.trim().is_empty() {
            return;
        }
        let term = self.query.clone();
        self.term = term.clone();
        let p = PLATFORMS[self.provider].0;
        self.number = n;
        self.serial += 1;
        let id = self.serial;
        self.searching = true;
        self.results = Results::default();
        self.spawn(move |_| Event::Found(id, search(&term, p, n)))
    }
    pub fn add(&mut self, i: usize) {
        let mut song = self.results.list[i].clone();
        if self
            .queue
            .iter()
            .any(|e| e.song.info["id"] == song.info["id"])
        {
            self.notify("这首歌已在下载队列中");
            return;
        }
        song.script = self.settings.selected.clone();
        self.notify(format!("《{}》已加入下载队列", song.name()));
        self.queue.push(Entry {
            song,
            file: None,
            sent: false,
            state: "等待中".into(),
            error: String::new(),
        });
        self.sync_queue();
    }
    pub fn sync_queue(&mut self) {
        if let Some(p) = self.playing.as_mut().filter(|p| p.queue) {
            let current = &p.song().info["id"];
            if let Some(i) = self
                .queue
                .iter()
                .position(|e| e.song.info["id"] == *current)
            {
                p.index = i;
                p.list = self.queue.iter().map(|e| e.song.clone()).collect()
            } else {
                p.list = vec![p.song().clone()];
                p.index = 0
            }
        }
    }
    pub fn volume(&self) -> f64 {
        if self.muted { 0. } else { self.settings.volume }
    }
    pub fn level(&mut self) {
        if let Some(a) = self.playing.as_ref().and_then(|p| p.audio.as_ref()) {
            let _ = a.player.SetVolume(self.volume());
        }
    }
    pub fn play(&mut self, queue: bool, index: usize) {
        let list: Vec<_> = if queue {
            self.queue.iter().map(|e| e.song.clone()).collect()
        } else {
            self.results.list.clone()
        };
        let t = &list[index];
        if self.playing.as_ref().is_some_and(|p| {
            p.song().info["id"] == t.info["id"]
                && p.song().script == t.script
                && p.status != "失败"
                && p.status != "已结束"
        }) {
            self.toggle();
            return;
        }
        self.begin(list, index, queue)
    }
    fn begin(&mut self, list: Vec<Song>, index: usize, queue: bool) {
        self.playing = Some(Playing {
            list,
            index,
            queue,
            audio: None,
            stop: Default::default(),
            paused: false,
            status: "解析中".into(),
            next: 0,
            quality: String::new(),
            resume: 0.,
        });
        self.resolve(0)
    }
    fn resolve(&mut self, start: usize) {
        let p = self.playing.as_mut().unwrap();
        let mut t = p.song().clone();
        t.quality = "auto".into();
        let stop = p.stop.clone();
        let sources = self.sources.clone();
        p.audio = None;
        p.status = "解析中".into();
        p.paused = false;
        if start == 0
            && let Some((id, script, time, addr)) = &self.previous
            && time.elapsed().as_secs() < 60
            && *id == t.info["id"]
            && *script == t.script
        {
            let _ = self.tx.send(Event::Resolved(
                stop,
                Ok((addr.0.clone(), 0, addr.2.clone())),
            ));
            return;
        }
        self.spawn(move |_| {
            Event::Resolved(stop.clone(), runtime::resolve(&t, &sources, start, stop))
        })
    }
    pub fn toggle(&mut self) {
        let Some(p) = self.playing.as_mut() else {
            return;
        };
        if let Some(a) = &p.audio {
            if p.paused {
                let _ = a.player.Play();
            } else {
                let _ = a.player.Pause();
            }
            p.paused = !p.paused;
        } else if p.status == "解析中" {
            self.playing = None
        } else {
            p.resume = 0.;
            self.resolve(0)
        }
    }
    pub fn skip(&mut self, delta: isize) {
        let Some(p) = self.playing.take() else { return };
        let Some(next) = p
            .index
            .checked_add_signed(delta)
            .filter(|n| *n < p.list.len())
        else {
            self.playing = Some(p);
            return;
        };
        self.begin(p.list.clone(), next, p.queue)
    }
    pub fn run_job(&mut self, nas: bool) {
        let mut items = vec![];
        for (i, e) in self.queue.iter_mut().enumerate() {
            if if nas {
                e.file.is_some() && !e.sent
            } else {
                e.file.is_none() || e.file.as_ref().is_some_and(|p| !p.exists())
            } {
                e.state = "排队中".into();
                e.error.clear();
                items.push((i, e.song.clone(), e.file.clone()))
            }
        }
        let stop = Arc::new(AtomicBool::new(false));
        self.job = Some(stop.clone());
        let s = self.settings.clone();
        let sources = self.sources.clone();
        self.spawn(move |tx| {
            for (i, t, path) in items {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                let send = |v: &str| {
                    let _ = tx.send(Event::Progress(i, v.into()));
                };
                let event = if nas {
                    send("提交中");
                    Event::Sent(i, nas::submit(&s, &path.unwrap(), stop.clone()))
                } else {
                    send("解析中");
                    Event::Saved(
                        i,
                        media::download(&t, &sources, &s.location, stop.clone(), &|n| {
                            send(&format!("下载 {n}%"))
                        }),
                    )
                };
                let _ = tx.send(event);
            }
            Event::Finished
        })
    }
    pub fn settings(&mut self, check: bool) {
        if let Err(e) = self.draft.validate() {
            self.connection = e.to_string();
            return;
        }
        let mut s = self.settings.clone();
        s.api_base = self.draft.api_base.clone();
        s.token = self.draft.token.clone();
        s.remote_dir = self.draft.remote_dir.clone();
        if let Err(e) = s.store() {
            self.connection = e.to_string();
            return;
        }
        self.read_error = false;
        self.settings = s.clone();
        self.connection = "已加密保存".into();
        if check {
            self.checking = true;
            self.connection = "正在连接…".into();
            self.spawn(move |_| Event::Tested(nas::test(&s)))
        }
    }
    pub fn install_source(&mut self, src: Source) -> Result<()> {
        src.write()?;
        self.previous = None;
        let fresh = sources()?;
        ensure!(fresh.iter().any(|s| s.id == src.id), "音源读取失败");
        self.sources = fresh;
        self.settings.selected = src.id.clone();
        for t in &mut self.results.list {
            t.script = src.id.clone()
        }
        self.store();
        self.notify("已选用新音源");
        Ok(())
    }
    pub fn import(&mut self, replace: bool) -> Result<()> {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("洛雪音乐源", &["js"])
            .pick_file()
        {
            ensure!(path.metadata()?.len() <= MAX, "音源文件超过 5 MB");
            let id = if replace {
                self.settings.selected.clone()
            } else {
                format!("{:016x}", rand::random::<u64>())
            };
            self.install_source(Source::new(&id, fs::read_to_string(path)?)?)?
        }
        Ok(())
    }
    pub fn source_update(&mut self) {
        self.updating_source = true;
        if let Some((n, h)) = self.candidate.take() {
            self.source_msg = "正在下载音源…".into();
            self.spawn(move |_| Event::UpdatedSource(update::fetch_source(n, &h)))
        } else {
            self.source_msg = "正在检查…".into();
            self.spawn(|_| Event::CheckedSource(update::check_source()))
        }
    }
    pub fn update_app(&mut self) {
        if self.updated.is_some() {
            self.confirm = Some(Confirm::Install);
            return;
        }
        self.updating = true;
        if let Some(r) = self.release.clone() {
            let proxy = self.settings.update_proxy;
            self.update_msg = if proxy {
                "正在通过加速站下载"
            } else {
                "正在从 GitHub 下载"
            }
            .into();
            self.spawn(move |tx| {
                Event::Ready(update::download(&r, proxy, |n| {
                    let _ = tx.send(Event::Percent(n));
                }))
            })
        } else {
            self.update_msg = "正在检查…".into();
            self.spawn(|_| Event::Checked(update::check()))
        }
    }
    pub fn apply(&mut self, confirm: Confirm) -> Result<()> {
        match confirm {
            Confirm::Download => self.run_job(false),
            Confirm::Nas => self.run_job(true),
            Confirm::Clear => {
                self.queue.clear();
                self.sync_queue()
            }
            Confirm::Import => self.import(true)?,
            Confirm::Install => {
                ensure!(
                    self.job.is_none() && nas::RELAYS.load(Ordering::SeqCst) == 0,
                    "请等待下载或 NAS 传输结束"
                );
                update::install(
                    self.updated.as_ref().unwrap(),
                    self.release.as_ref().unwrap(),
                )?;
                self.ctx.send_viewport_cmd(egui::ViewportCommand::Close)
            }
        }
        Ok(())
    }

    pub fn poll(&mut self) {
        while let Ok(event) = self.rx.try_recv() {
            match event {
                Event::Found(id, r) if id == self.serial => {
                    self.searching = false;
                    match r {
                        Ok(mut out) => {
                            for song in &mut out.list {
                                song.script = self.settings.selected.clone()
                            }
                            self.results = out
                        }
                        Err(_) => self.results.warning = "搜索失败，请稍后重试".into(),
                    }
                }
                Event::Found(..) => (),
                Event::Resolved(stop, address) => {
                    let vol = self.volume();
                    if let Some(p) = self
                        .playing
                        .as_mut()
                        .filter(|p| Arc::ptr_eq(&p.stop, &stop))
                    {
                        if let Ok((url, next, q)) = address {
                            p.next = next;
                            p.quality = q.clone();
                            if let Ok(a) = media::Audio::new(&url, vol) {
                                self.previous = Some((
                                    txt(&p.song().info["id"]),
                                    p.song().script.clone(),
                                    Instant::now(),
                                    (url, next, q),
                                ));
                                p.audio = Some(a);
                                p.status = "缓冲中".into()
                            } else {
                                self.previous = None;
                                self.resolve(next)
                            }
                        } else {
                            p.status = "失败".into();
                            self.notify("无法播放，请重试或更换音源")
                        }
                    }
                }
                Event::Progress(i, state) => self.queue[i].state = state,
                Event::Saved(i, r) => {
                    let e = &mut self.queue[i];
                    match r {
                        Ok(f) => {
                            e.file = Some(f);
                            e.state = "已完成".into()
                        }
                        Err(err) => {
                            e.error = err.to_string();
                            e.state = if e.error == "已取消" {
                                "已取消"
                            } else {
                                "下载失败"
                            }
                            .into()
                        }
                    }
                }
                Event::Sent(i, r) => {
                    let e = &mut self.queue[i];
                    match r {
                        Ok(id) => {
                            e.sent = true;
                            e.state = "NAS 已接收".into();
                            e.error = format!("任务 {id}")
                        }
                        Err(err) => {
                            e.state = "提交失败".into();
                            e.error = err.to_string();
                            self.notify(err.to_string())
                        }
                    }
                }
                Event::Finished => {
                    self.job = None;
                    for e in &mut self.queue {
                        if e.state == "排队中" {
                            e.state = "已取消".into()
                        }
                    }
                    self.notify("队列处理结束，请查看各曲目状态")
                }
                Event::Tested(r) => {
                    self.checking = false;
                    self.connection = r.unwrap_or_else(|e| e.to_string())
                }
                Event::CheckedSource(r) => {
                    self.updating_source = false;
                    self.source_msg = match r {
                        Ok((n, h)) if self.sources.iter().all(|s| s.version() < n) => {
                            self.candidate = Some((n, h));
                            format!("发现新版 v{n}")
                        }
                        Ok((n, _)) => format!("默认音源已是最新 · 仓库 v{n}"),
                        Err(_) => "检查失败，请稍后再试".into(),
                    }
                }
                Event::UpdatedSource(r) => {
                    self.updating_source = false;
                    self.source_msg = match r.and_then(|s| self.install_source(s)) {
                        Ok(()) => "已更新并选用新版".into(),
                        Err(_) => "更新失败，已保留原音源".into(),
                    }
                }
                Event::Checked(r) => {
                    self.updating = false;
                    self.update_msg = match r {
                        Ok(Some(release)) => {
                            let msg = format!("发现新版本 {}", release.tag);
                            self.release = Some(release);
                            msg
                        }
                        Ok(None) => "已是最新版本".into(),
                        Err(_) => "检查失败，请检查 GitHub 连接".into(),
                    }
                }
                Event::Percent(n) => self.update_msg = format!("正在下载 {n}%"),
                Event::Ready(r) => {
                    self.updating = false;
                    self.update_msg = match r {
                        Ok(path) => {
                            self.updated = Some(path);
                            "更新已校验".into()
                        }
                        Err(_) => "下载或校验失败，请切换线路后重试".into(),
                    }
                }
            }
        }
        if self.playing.is_some() || self.job.is_some() || self.updating || self.searching {
            self.ctx.request_repaint_after(Duration::from_millis(150))
        }
        if let Some(p) = &mut self.playing
            && let Some(a) = &p.audio
        {
            let (t, total) = a.time();
            if a.failed.load(Ordering::Acquire)
                || (!p.paused && t == 0. && a.opened.elapsed().as_secs() > 18)
            {
                self.previous = None;
                if p.paused {
                    p.audio = None;
                    p.status = "失败".into()
                } else {
                    let next = p.next;
                    p.resume = t.max(p.resume);
                    self.resolve(next)
                }
            } else if a.ended.load(Ordering::Acquire) {
                p.audio = None;
                p.status = "已结束".into();
                if p.index + 1 < p.list.len() {
                    self.skip(1)
                }
            } else if a.playing() {
                p.status = p.quality.clone();
                if p.resume > 0. && total > p.resume {
                    let _ = a.seek(p.resume);
                    p.resume = 0.
                }
            }
        }
    }
}
