use super::*;
use std::net::TcpListener;
fn sample() -> Vec<u8> {
    let size = 16000u32 * 8;
    let mut body = b"RIFF".to_vec();
    body.extend((size + 36).to_le_bytes());
    body.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x80\x3e\0\0\x02\0\x10\0data");
    body.extend(size.to_le_bytes());
    body.resize(44 + size as usize, 0);
    body
}
fn serve() -> String {
    let sock = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/test.wav", sock.local_addr().unwrap());
    let server = tiny_http::Server::from_listener(sock, None).unwrap();
    thread::spawn(move || {
        while let Ok(Some(r)) = server.recv_timeout(Duration::from_secs(12)) {
            let _ = r.respond(
                tiny_http::Response::from_data(sample()).with_header(
                    "Content-Type: audio/wav"
                        .parse::<tiny_http::Header>()
                        .unwrap(),
                ),
            );
        }
    });
    url
}
#[test]
fn audio() -> Result<()> {
    media::init();
    let a = media::Audio::new(&serve(), 0.)?;
    for _ in 0..100 {
        if a.time().0 > 0.2 {
            break;
        }
        thread::sleep(Duration::from_millis(100))
    }
    assert!(
        a.time().0 > 0.1,
        "time {:?} fail {}",
        a.time(),
        a.failed.load(Ordering::Relaxed)
    );
    a.player.Pause()?;
    a.seek(3.)?;
    a.player.Play()?;
    thread::sleep(Duration::from_millis(600));
    assert!(a.time().0 >= 3.);
    Ok(())
}
#[test]
fn plugin_download() -> Result<()> {
    let url = serve();
    let s = Source::new(
        "test",
        format!(
            "/* @name 测试 */\nlx.on('request',async p=>new Promise(resolve=>setTimeout(()=>resolve('{}'),5)));lx.send('inited',{{sources:{{kw:{{qualitys:['320k']}}}}}})",
            url
        ),
    )?;
    let song = Song {
        script: s.id.clone(),
        quality: "320k".into(),
        info: json!({"name":"测试:/","source":"kw","songmid":"1"}),
    };
    let dir = tempfile::tempdir()?;
    let path = media::download(&song, &[s], dir.path(), Default::default(), &|_| {})?;
    assert_eq!(fs::read(&path)?, sample());
    let second = media::transfer(&url, dir.path(), &song, &AtomicBool::new(false), &|_| {})?;
    assert_ne!(path, second);
    assert!(media::transfer(&url, dir.path(), &song, &AtomicBool::new(true), &|_| {}).is_err());
    assert_eq!(fs::read_dir(dir.path())?.count(), 2);
    Ok(())
}
#[test]
fn settings() -> Result<()> {
    let data = b"test";
    assert_eq!(protect(&protect(data, true)?, false)?, data);
    let mut imported = Settings {
        token: "fixture".into(),
        ..Default::default()
    };
    assert!(!imported.update_proxy);
    imported.api_base = "http://127.0.0.1:9932".into();
    imported.update_proxy = true;
    let bytes = protect(&serde_json::to_vec(&imported)?, true)?;
    assert!(serde_json::from_slice::<Settings>(&protect(&bytes, false)?)?.update_proxy);
    imported.validate()?;
    Ok(())
}
#[test]
#[ignore]
fn live_search() -> Result<()> {
    let r = search("茉莉花", "all", 1)?;
    for (k, n) in &PLATFORMS[..4] {
        println!(
            "{n} {}",
            r.list.iter().filter(|x| x.info["source"] == *k).count()
        )
    }
    assert!(r.warning.is_empty(), "{}", r.warning);
    Ok(())
}

#[test]
#[ignore]
fn desktop() {
    use eframe::egui::*;
    use winit::platform::windows::EventLoopBuilderExtWindows;
    struct Preview {
        inner: app::App,
        frame: u32,
        shot: u32,
    }
    impl eframe::App for Preview {
        fn raw_input_hook(&mut self, _: &Context, input: &mut RawInput) {
            // Keep OS mouse motion and focus changes out of the synthetic pointer sequence.
            input
                .events
                .retain(|e| matches!(e, Event::Screenshot { .. }));
            input.focused = true;
            input.time = Some(self.frame as f64 / 60.);
            let pos = match self.frame / 4 {
                1 => pos2(1150., 358.),
                2 => pos2(1150., 422.),
                3 => pos2(80., 160.),
                4 => pos2(80., 110.),
                5 => pos2(151., 784.),
                6 => pos2(184., 784.),
                _ => return,
            };
            input.events.push(Event::PointerMoved(pos));
            if self.frame % 4 < 2 {
                return;
            }
            input.events.push(Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: self.frame.is_multiple_of(2),
                modifiers: Modifiers::default(),
            });
        }
        fn update(&mut self, ctx: &eframe::egui::Context, frame: &mut eframe::Frame) {
            self.frame += 1;
            if self.shot >= 9 || self.frame > 600 {
                ctx.send_viewport_cmd(ViewportCommand::Close);
                return;
            }
            let snap = ctx.input(|i| {
                i.events.iter().find_map(|e| {
                    if let Event::Screenshot { image, .. } = e {
                        Some(image.clone())
                    } else {
                        None
                    }
                })
            });
            if let Some(img) = snap {
                assert!(img.pixels.iter().any(|p| *p != img.pixels[0]));
                image::save_buffer(
                    format!("target/screen{}.png", self.shot),
                    &img.pixels
                        .iter()
                        .flat_map(|p| p.to_array())
                        .collect::<Vec<_>>(),
                    img.width() as u32,
                    img.height() as u32,
                    image::ColorType::Rgba8,
                )
                .unwrap();
                self.shot += 1;
                if self.shot == 1 {
                    ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(980., 680.)));
                    self.inner.settings.light = true
                }
                if self.shot > 1 && self.shot < 6 {
                    self.inner.page = (self.shot - 1) as usize
                }
                if self.shot == 6 {
                    self.inner.page = 0;
                    self.inner.clear();
                    self.inner.playing = None;
                    self.inner.queue.clear();
                    self.inner.settings.light = false;
                    ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(1240., 820.)));
                }
                if self.shot == 7 {
                    self.inner.settings.light = true;
                    ctx.set_zoom_factor(1.25);
                }
                if self.shot == 8 {
                    ctx.set_zoom_factor(1.5);
                }
                if self.shot >= 9 {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                    return;
                }
            }
            if self.frame == 1 {
                self.inner.query = "搜索测试".into();
                for n in 0..32 {
                    self.inner.results.list.push(Song{quality:"flac24bit".into(),script:"test".into(),info:json!({"id":format!("tx:{n}"),"name":"茉莉花（交响乐版）","songmid":"test","source":"tx","singer":"测试歌手","albumName":"中国民歌精选","interval":"03:28","types":[{"type":"flac24bit"},{"type":"128k"}]})});
                }
                self.inner.results.size = 30;
                self.inner.results.total = 145;
                self.inner.settings.light = false;
                self.inner.notice.clear();
                self.inner.playing = Some(app::Playing {
                    list: self.inner.results.list.clone(),
                    index: 0,
                    queue: false,
                    audio: None,
                    stop: Default::default(),
                    status: "已结束".into(),
                    paused: true,
                    next: 0,
                    quality: "320k".into(),
                    resume: 0.,
                });
                self.inner.draft = Settings::default();
                self.inner.settings.location = PathBuf::from("D:/Music");
            }

            match ((self.frame - 1) / 4) * 2 + 1 {
                5 => assert_eq!(self.inner.queue.len(), 1),
                7 => assert_eq!(self.inner.queue.len(), 2),
                9 => assert_eq!(self.inner.page, 1),
                11 => assert_eq!(self.inner.page, 0),
                13 => assert!(self.inner.settings.light),
                15 => assert!(!self.inner.settings.light),
                _ => (),
            }
            if self.frame >= 32 && self.frame.is_multiple_of(8) {
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
            if self.frame == 30 {
                self.inner.notice.clear();
            }
            self.inner.update(ctx, frame);
            ctx.request_repaint()
        }
    }
    let opts = eframe::NativeOptions {
        event_loop_builder: Some(Box::new(|b| {
            b.with_any_thread(true);
        })),
        viewport: ViewportBuilder::default()
            .with_decorations(false)
            .with_inner_size([1240., 820.]),
        ..Default::default()
    };
    eframe::run_native(
        "Luoxue UI test",
        opts,
        Box::new(|cc| {
            Ok(Box::new(Preview {
                inner: ui::create(cc),
                frame: 0,
                shot: 0,
            }))
        }),
    )
    .unwrap();
    assert!(Path::new("target/screen8.png").exists());
}
