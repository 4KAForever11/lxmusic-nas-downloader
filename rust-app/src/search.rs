use crate::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use sha1::{Digest, Sha1};

pub const PLATFORMS: [(&str, &str); 5] = [
    ("kw", "酷我音乐"),
    ("kg", "酷狗音乐"),
    ("tx", "企鹅音乐"),
    ("wy", "网易音乐"),
    ("all", "聚合搜索"),
];
pub fn platform(s: &str) -> &'static str {
    PLATFORMS
        .iter()
        .find(|p| p.0 == s)
        .map(|p| p.1)
        .unwrap_or("其他")
}
pub fn clock(sec: u64) -> String {
    format!("{:02}:{:02}", sec / 60, sec % 60)
}
pub fn qualities(t: &Value) -> Vec<&'static str> {
    let mut q: Vec<_> = ["flac24bit", "flac", "320k", "128k"]
        .into_iter()
        .filter(|&k| rows(&t["types"]).iter().any(|e| e["type"] == k))
        .collect();
    if q.is_empty() {
        q = vec!["320k", "128k", "flac"]
    }
    q
}
#[derive(Clone)]
pub struct Song {
    pub info: Value,
    pub quality: String,
    pub script: String,
}
impl Song {
    pub fn name(&self) -> &str {
        self.info["name"].as_str().unwrap_or("")
    }
    pub fn singer(&self) -> &str {
        self.info["singer"].as_str().unwrap_or("")
    }
}
#[derive(Default)]
pub struct Results {
    pub list: Vec<Song>,
    pub total: u64,
    pub size: u64,
    pub warning: String,
}
fn number(v: &Value) -> u64 {
    txt(v).parse().unwrap_or(0)
}
fn decode(v: &Value) -> String {
    percent_encoding::percent_decode_str(&txt(v))
        .decode_utf8_lossy()
        .into_owned()
}
fn people(v: &Value) -> String {
    rows(v)
        .iter()
        .map(|x| {
            if x.is_string() {
                txt(x)
            } else {
                txt(&x["name"])
            }
        })
        .collect::<Vec<_>>()
        .join("、")
}
fn parse(p: &str, v: &Value) -> Result<Results> {
    let (list, total) = match p {
        "kw" => (&v["abslist"], &v["TOTAL"]),
        "kg" => (&v["data"]["lists"], &v["data"]["total"]),
        "tx" => (&v["body"]["song"]["list"], &v["meta"]["sum"]),
        _ => (&v["result"]["songs"], &v["result"]["songCount"]),
    };
    ensure!(list.is_array(), "平台返回格式异常");
    let mut result = Results {
        total: number(total).max(rows(list).len() as u64),
        size: if p == "tx" { 50 } else { 30 },
        ..Default::default()
    };
    let re = regex::Regex::new(r"level:\w+,bitrate:(\d+),format:\w+,size:([\w.]+)")?;
    for x in rows(list) {
        let mut types = vec![];
        let mut extra = json!({});
        let (mid, name, singer, album, secs) = match p {
            "kw" => {
                for m in re.captures_iter(&txt(&x["N_MINFO"])) {
                    let q = match &m[1] {
                        "128" => "128k",
                        "320" => "320k",
                        "2000" => "flac",
                        "4000" => "flac24bit",
                        _ => continue,
                    };
                    types.push(json!({"type":q,"size":&m[2]}))
                }
                (
                    txt(&x["MUSICRID"]).trim_start_matches("MUSIC_").to_string(),
                    decode(&x["SONGNAME"]),
                    decode(&x["ARTIST"]),
                    decode(&x["ALBUM"]),
                    number(&x["DURATION"]),
                )
            }
            "kg" => {
                for (pre, q) in [
                    ("", "128k"),
                    ("HQ", "320k"),
                    ("SQ", "flac"),
                    ("Res", "flac24bit"),
                ] {
                    let size = &x[format!("{pre}FileSize")];
                    if number(size) > 0 {
                        types.push(json!({"type":q,"size":txt(size),"hash":txt(&x[format!("{pre}FileHash")])}))
                    }
                }
                extra["hash"] = json!(txt(&x["FileHash"]));
                (
                    txt(&x["Audioid"]),
                    format!("{} {}", decode(&x["OriSongName"]), decode(&x["Suffix"]))
                        .trim()
                        .into(),
                    people(&x["Singers"]),
                    decode(&x["AlbumName"]),
                    number(&x["Duration"]),
                )
            }
            "tx" => {
                for (field, q) in [
                    ("size_128mp3", "128k"),
                    ("size_320mp3", "320k"),
                    ("size_flac", "flac"),
                    ("size_hires", "flac24bit"),
                ] {
                    let size = &x["file"][field];
                    if number(size) > 0 {
                        types.push(json!({"type":q,"size":txt(size)}))
                    }
                }
                extra = json!({"songId":txt(&x["id"]),"strMediaMid":txt(&x["file"]["media_mid"]),"albumMid":txt(&x["album"]["mid"])});
                (
                    txt(&x["mid"]),
                    txt(x.get("title").unwrap_or(&x["name"])),
                    people(&x["singer"]),
                    txt(&x["album"]["name"]),
                    number(&x["interval"]),
                )
            }
            _ => {
                let rate = number(&x["privilege"]["maxbr"]);
                for (k, q, limit) in [
                    ("hr", "flac24bit", u64::MAX),
                    ("sq", "flac", 999000),
                    ("h", "320k", 320000),
                    ("l", "128k", 128000),
                ] {
                    if rate >= limit || k == "hr" && x["privilege"]["maxBrLevel"] == "hires" {
                        types.push(json!({"type":q,"size":txt(&x[k]["size"])}))
                    }
                }
                extra["img"] = x["al"]["picUrl"].clone();
                let d = number(x.get("dt").unwrap_or(&x["duration"]));
                (
                    txt(&x["id"]),
                    txt(&x["name"]),
                    people(x.get("ar").unwrap_or(&x["artists"])),
                    txt(&x.get("al").unwrap_or(&x["album"])["name"]),
                    if d > 10000 { d / 1000 } else { d },
                )
            }
        };
        if mid.is_empty() {
            continue;
        }
        let mut info = json!({"source":p,"id":format!("{p}:{mid}:{}",txt(&extra["hash"])),"songmid":mid,"name":name,"singer":singer,"albumName":album,"interval":clock(secs),"types":types});
        info.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        result.list.push(Song {
            quality: qualities(&info)[0].into(),
            info,
            script: String::new(),
        })
    }
    Ok(result)
}
fn sign(payload: &str) -> String {
    let hash = Sha1::digest(payload.as_bytes());
    let hex = format!("{hash:x}");
    let part = |indices: [usize; 8]| {
        indices
            .into_iter()
            .filter_map(|i| hex.as_bytes().get(i).map(|b| *b as char))
            .collect::<String>()
    };
    let mask = [
        89, 39, 179, 150, 218, 82, 58, 252, 177, 52, 186, 123, 120, 64, 242, 133, 143, 161, 121,
        179,
    ];
    let encoded = STANDARD
        .encode(
            hash.iter()
                .zip(mask)
                .map(|(a, b)| a ^ b)
                .collect::<Vec<u8>>(),
        )
        .replace(['/', '+', '='], "");
    format!(
        "zzc{}{}{}",
        part([23, 14, 6, 36, 16, 40, 7, 19]),
        encoded,
        part([16, 1, 32, 12, 19, 27, 8, 5])
    )
    .to_lowercase()
}
fn one(p: &str, q: &str, page: u64) -> Result<Results> {
    let c = client();
    let res=match p{
 "kw"=>c.get(format!("https://search.kuwo.cn/r.s?client=kt&pn={}&rn=30&uid=794762570&ver=kwplayer_ar_9.2.2.1&vipver=1&show_copyright_off=1&newver=1&ft=music&cluster=0&strategy=2012&encoding=utf8&rformat=json&vermerge=1&mobi=1&issubtitle=1",page-1)).query(&[("all",q)]),
 "kg"=>c.get(format!("https://songsearch.kugou.com/song_search_v2?platform=AndroidFilter&iscorrection=1&hifiquality=0&pagesize=30&PrivilegeFilter=0&page={page}")).query(&[("keyword",q)]),
 "tx"=>{
 let mut error=anyhow!("企鹅音乐暂不可用");
 for attempt in 0..3{
 if attempt>0{thread::sleep(Duration::from_millis(250*attempt))}
 let data=json!({"comm":{"_channelid":"0","_os_version":"6.2.9200-2","ct":"19","cv":"2151","guid":format!("{:032X}",rand::random::<u128>()),"patch":"118","psrf_access_token_expiresAt":0,"psrf_qqaccess_token":"","psrf_qqopenid":"","psrf_qqunionid":"","tmeAppID":"qqmusic","tmeLoginType":0,"uin":"0","wid":"7223299733393904640"},"music.search.SearchCgiService":{"module":"music.search.SearchCgiService","method":"DoSearchForQQMusicDesktop","param":{"grp":1,"num_per_page":50,"page_num":page,"query":q,"remoteplace":"txt.newclient.top","search_type":0,"searchid":format!("{:032X}{:05}",rand::random::<u128>(),rand::random::<u32>()%100000)}}}).to_string();
 let req=c.post(format!("https://u.y.qq.com/cgi-bin/musics.fcg?sign={}",sign(&data))).header("Content-Type","application/json").header("User-Agent","QQMusic 14090508(android 12)").body(data).timeout(Duration::from_secs(5));
 match request_json(req).and_then(|v|parse(p,&v.get("music.search.SearchCgiService").unwrap_or(&v["req"])["data"])){Ok(r)=>return Ok(r),Err(e)=>error=e}
 }
 return Err(error)
 },
 _=>c.post("https://music.163.com/api/cloudsearch/pc?csrf_token=").header("Origin","https://music.163.com").header("Referer","https://music.163.com/").header("User-Agent","Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/120.0 Safari/537.36").form(&[("s",q),("type","1"),("limit","30"),("offset",&((page-1)*30).to_string()),("total",if page==1{"true"}else{"false"}),("csrf_token","")])
 };
    parse(p, &request_json(res)?)
}
pub fn search(query: &str, p: &str, page: u64) -> Result<Results> {
    let q = query.trim();
    ensure!(
        !q.is_empty() && q.chars().count() <= 100,
        "请输入 1 到 100 个字符"
    );
    if p != "all" {
        return one(p, q, page);
    }
    thread::scope(|scope| {
        let tasks = PLATFORMS[..4]
            .iter()
            .map(|&(k, n)| (n, scope.spawn(move || one(k, q, page))))
            .collect::<Vec<_>>();
        let mut r = Results::default();
        for (name, h) in tasks {
            match h.join().unwrap_or_else(|_| Err(anyhow!("搜索失败"))) {
                Ok(row) => {
                    r.list.extend(row.list);
                    r.size += row.size;
                    r.total += row.total
                }
                Err(_) => r.warning.push_str(&format!("{name}暂不可用  ")),
            }
        }
        ensure!(r.size > 0, "搜索服务暂不可用");
        Ok(r)
    })
}
