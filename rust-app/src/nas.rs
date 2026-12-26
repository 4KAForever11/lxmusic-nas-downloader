use crate::*;
use std::{
    io::{Seek, SeekFrom},
    net::{ToSocketAddrs, UdpSocket},
    sync::atomic::AtomicUsize,
};
use tiny_http::{Header, Method, Response, Server, StatusCode};
pub static RELAYS: AtomicUsize = AtomicUsize::new(0);
fn api(s: &Settings, path: &str, data: Option<Value>) -> Result<Value> {
    let http = Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(15))
        .build()?;
    let url = format!("{}{path}", s.api_base);
    let req = if let Some(v) = data {
        http.post(url).json(&v)
    } else {
        http.get(url)
    };
    let r = req
        .bearer_auth(&s.token)
        .header("Accept", "application/json")
        .send()
        .context("无法连接 FNOS-API")?;
    let status = r.status();
    let v = r.json::<Value>().unwrap_or_default();
    if !status.is_success() || v["success"] == false {
        let detail = ["errmsg", "message", "error", "stderr", "hint"]
            .iter()
            .filter_map(|k| v[*k].as_str())
            .collect::<Vec<_>>()
            .join(" ");
        let hint = match status.as_u16() {
            401 | 403 => "请检查 Token",
            404 => "请核对 9932 端口及 FPK 版本",
            _ => "",
        };
        bail!(
            "FNOS-API {status} {hint} {}",
            detail
                .replace(&s.token, "***")
                .chars()
                .take(320)
                .collect::<String>()
        )
    }
    ensure!(v.is_object(), "FNOS-API 响应异常");
    Ok(v.get("data").cloned().unwrap_or(v))
}
pub fn test(s: &Settings) -> Result<String> {
    let v = api(s, "/api/system/host-name", None)?;
    let conf = api(s, "/api/config", None).unwrap_or_default();
    let host = txt(&conf["nas_host"]);
    let backend = if host == "localhost" || host == "127.0.0.1" {
        "，请检查 FPK 内部 NAS 地址和 WebSocket 端口".into()
    } else if !host.is_empty() {
        format!(" · 后端 {host}:{}", txt(&conf["nas_port"]))
    } else {
        String::new()
    };
    Ok(format!(
        "已连接 {}{backend}",
        txt(v.get("hostName").unwrap_or(&v["hostname"]))
    ))
}
fn range(header: Option<&str>, size: u64) -> Option<(u64, u64)> {
    let last = size.checked_sub(1)?;
    let Some(h) = header else {
        return Some((0, last));
    };
    let (a, b) = h.strip_prefix("bytes=")?.split_once('-')?;
    let (start, end) = if a.is_empty() {
        (size.saturating_sub(b.parse().ok()?), last)
    } else {
        (
            a.parse().ok()?,
            if b.is_empty() {
                last
            } else {
                last.min(b.parse().ok()?)
            },
        )
    };
    (start <= end).then_some((start, end))
}
fn relay(s: &Settings, path: PathBuf, alive: Arc<AtomicBool>) -> Result<String> {
    let url = http_url(&s.api_base)?;
    let dest = (
        url.host_str().context("NAS 主机无效")?,
        url.port_or_known_default().unwrap(),
    )
        .to_socket_addrs()?
        .find(|a| a.is_ipv4())
        .context("没有 IPv4 地址")?;
    let socket = UdpSocket::bind("0.0.0.0:0")?;
    socket.connect(dest)?;
    let server =
        Server::http((socket.local_addr()?.ip(), 0)).map_err(|_| anyhow!("无法创建传输服务"))?;
    let file = path.file_name().context("文件名无效")?.to_string_lossy();
    let name = percent_encoding::utf8_percent_encode(&file, percent_encoding::NON_ALPHANUMERIC)
        .to_string()
        .replace("%2E", ".")
        .replace("%2D", "-")
        .replace("%5F", "_");
    let route = format!("/nas-transfer/{:032x}/{name}", rand::random::<u128>());
    let uri = format!("http://{}{route}", server.server_addr());
    let size = path.metadata()?.len();
    ensure!(size > 0, "文件为空");
    RELAYS.fetch_add(1, Ordering::SeqCst);
    thread::spawn(move || {
        let mut expires = Instant::now() + Duration::from_secs(900);
        while Instant::now() < expires && alive.load(Ordering::Relaxed) {
            let Ok(Some(req)) = server.recv_timeout(Duration::from_millis(400)) else {
                continue;
            };
            if req.url() != route || !matches!(req.method(), Method::Head | Method::Get) {
                let _ = req.respond(Response::empty(404));
                continue;
            }
            let field = req
                .headers()
                .iter()
                .find(|h| h.field.equiv("Range"))
                .map(|h| h.value.as_str());
            let Some((from, to)) = range(field, size) else {
                let _ = req.respond(Response::empty(416));
                continue;
            };
            let Ok(mut file) = fs::File::open(&path) else {
                let _ = req.respond(Response::empty(404));
                break;
            };
            if file.seek(SeekFrom::Start(from)).is_err() {
                break;
            }
            let mut headers = vec![
                "Accept-Ranges: bytes".parse::<Header>().unwrap(),
                format!("Content-Disposition: attachment; filename*=UTF-8''{name}")
                    .parse()
                    .unwrap(),
                if name.ends_with(".flac") {
                    "Content-Type: audio/flac"
                } else {
                    "Content-Type: audio/mpeg"
                }
                .parse()
                .unwrap(),
            ];
            if field.is_some() {
                headers.push(
                    format!("Content-Range: bytes {from}-{to}/{size}")
                        .parse()
                        .unwrap(),
                )
            }
            let len = to - from + 1;
            let resp = Response::new(
                StatusCode(if field.is_some() { 206 } else { 200 }),
                headers,
                file.take(len),
                Some(len as usize),
                None,
            );
            let get = req.method() == &Method::Get;
            if req.respond(resp).is_ok() && get && to == size - 1 {
                expires = Instant::now() + Duration::from_secs(10)
            }
        }
        RELAYS.fetch_sub(1, Ordering::SeqCst);
    });
    Ok(uri)
}
pub fn submit(s: &Settings, path: &Path, stop: Arc<AtomicBool>) -> Result<String> {
    ensure!(path.is_file(), "请先下载到本机");
    let target = format!(
        "{}/{}",
        s.remote_dir,
        path.file_name().unwrap().to_string_lossy()
    );
    let v = api(
        s,
        "/api/file/check-upload",
        Some(json!({"path":target,"size":path.metadata()?.len(),"overwrite":false})),
    )?;
    ensure!(
        !(v["skip"] == true || v["skip"] == 1 || v["result"] == "skip"),
        "NAS 已存在同名文件，已跳过"
    );
    ensure!(!stop.load(Ordering::Relaxed), "已取消");
    let alive = Arc::new(AtomicBool::new(true));
    let uri = relay(s, path.into(), alive.clone())?;
    match api(
        s,
        "/api/download/add-uri",
        Some(json!({"uri":uri,"saveDir":s.remote_dir})),
    ) {
        Ok(data) => Ok(txt(data
            .get("id")
            .or(data.get("taskId"))
            .or(data.get("task_id"))
            .unwrap_or(&data["task"]["id"]))),
        Err(e) => {
            alive.store(false, Ordering::Relaxed);
            Err(e)
        }
    }
}
#[test]
fn mock_nas() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("中文 测试.mp3");
    fs::write(&path, b"abcde")?;
    let server = Server::http("127.0.0.1:0").unwrap();
    let s = Settings {
        api_base: format!("http://{}", server.server_addr()),
        token: "fake".into(),
        ..Default::default()
    };
    let task = thread::spawn(move || {
        for (i, expected) in [
            "/api/file/check-upload",
            "/api/download/add-uri",
            "/api/file/check-upload",
        ]
        .iter()
        .enumerate()
        {
            let mut req = server
                .recv_timeout(Duration::from_secs(4))
                .unwrap()
                .unwrap();
            assert_eq!(req.url(), *expected);
            assert!(
                req.headers()
                    .iter()
                    .any(|h| h.field.equiv("Authorization") && h.value == "Bearer fake")
            );
            let v: Value = serde_json::from_reader(req.as_reader()).unwrap();
            if i == 1 {
                let uri = txt(&v["uri"]);
                assert_eq!(
                    client().get(format!("{uri}x")).send().unwrap().status(),
                    404
                );
                assert_eq!(
                    client().head(&uri).send().unwrap().headers()["content-length"],
                    "5"
                );
                let part = client()
                    .get(&uri)
                    .header("Range", "bytes=1-3")
                    .send()
                    .unwrap();
                assert_eq!(part.status(), 206);
                assert_eq!(part.text().unwrap(), "bcd");
                assert_eq!(client().get(uri).send().unwrap().text().unwrap(), "abcde");
            } else {
                assert_eq!(v["overwrite"], false);
                assert_eq!(v["size"], 5)
            }
            req.respond(Response::from_string(
                json!({"data":{"skip":i==2,"id":123}}).to_string(),
            ))
            .unwrap();
        }
    });
    assert_eq!(submit(&s, &path, Default::default())?, "123");
    assert!(
        submit(&s, &path, Default::default())
            .unwrap_err()
            .to_string()
            .contains("跳过")
    );
    task.join().unwrap();
    Ok(())
}
