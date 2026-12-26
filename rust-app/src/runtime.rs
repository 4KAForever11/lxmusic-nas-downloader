use crate::*;
use aes::cipher::{BlockEncryptMut, KeyInit, KeyIvInit, block_padding::Pkcs7};
use base64::{Engine, engine::general_purpose::STANDARD};
use md5::{Digest, Md5};
use rquickjs::{CatchResultExt, Context as JsContext, Function, Runtime};
use rsa::{
    RsaPublicKey, pkcs1::DecodeRsaPublicKey, pkcs8::DecodePublicKey, traits::PublicKeyParts,
};
pub const FALLBACKS: [&str; 3] = [
    include_str!("../../fallback-sources/fish.js"),
    include_str!("../../fallback-sources/jiexiang.js"),
    include_str!("../../fallback-sources/sixyin.js"),
];

fn bytes(v: &Value) -> Vec<u8> {
    if let Some(s) = v.as_str() {
        return s.as_bytes().to_vec();
    }
    rows(v)
        .iter()
        .map(|v| v.as_u64().unwrap_or(0) as u8)
        .collect()
}
fn util(op: &str, v: &Value) -> Result<Value> {
    let b = bytes(&v[0]);
    let mode = v[1].as_str().unwrap_or("utf8");
    Ok(match op {
        "md5" => json!(format!("{:x}", Md5::digest(&b))),
        "randomBytes" => {
            let n = v[0].as_u64().unwrap_or_default();
            ensure!(n <= 65536, "size");
            let mut b = vec![0; n as usize];
            rand::RngCore::fill_bytes(&mut rand::rngs::OsRng, &mut b);
            json!(b)
        }
        "from" => match mode {
            "base64" => json!(STANDARD.decode(&b)?),
            "hex" => json!(
                b.as_chunks::<2>()
                    .0
                    .iter()
                    .map(
                        |c| u8::from_str_radix(std::str::from_utf8(c).unwrap_or(""), 16)
                            .unwrap_or(0)
                    )
                    .collect::<Vec<_>>()
            ),
            "binary" | "latin1" if v[0].is_string() => {
                json!(txt(&v[0]).chars().map(|c| c as u8).collect::<Vec<_>>())
            }
            _ => json!(b),
        },
        "bufToString" => json!(match mode {
            "base64" => STANDARD.encode(b),
            "hex" => b.iter().map(|n| format!("{n:02x}")).collect::<String>(),
            "binary" | "latin1" => b.into_iter().map(char::from).collect(),
            _ => String::from_utf8_lossy(&b).into_owned(),
        }),
        "aesEncrypt" => {
            let key = bytes(&v[2]);
            let iv = bytes(&v[3]);
            macro_rules! enc {
                ($t:ty) => {
                    if mode.ends_with("ecb") {
                        ecb::Encryptor::<$t>::new_from_slice(&key)
                            .map_err(|_| anyhow!("key"))?
                            .encrypt_padded_vec_mut::<Pkcs7>(&b)
                    } else {
                        cbc::Encryptor::<$t>::new_from_slices(&key, &iv)
                            .map_err(|_| anyhow!("iv"))?
                            .encrypt_padded_vec_mut::<Pkcs7>(&b)
                    }
                };
            }
            json!(match key.len() {
                16 => enc!(aes::Aes128),
                24 => enc!(aes::Aes192),
                32 => enc!(aes::Aes256),
                _ => bail!("key"),
            })
        }
        "rsaEncrypt" => {
            let pem = String::from_utf8(bytes(&v[1]))?;
            let k = RsaPublicKey::from_public_key_pem(&pem)
                .or_else(|_| RsaPublicKey::from_pkcs1_pem(&pem))?;
            let n = rsa::hazmat::rsa_encrypt(&k, &rsa::BigUint::from_bytes_be(&b))?.to_bytes_be();
            let mut out = vec![0; k.size() - n.len()];
            out.extend(n);
            json!(out)
        }
        "inflate" => {
            let mut out = vec![];
            flate2::read::ZlibDecoder::new(&b[..])
                .take(MAX)
                .read_to_end(&mut out)?;
            json!(out)
        }
        "deflate" => {
            let mut f = flate2::write::ZlibEncoder::new(vec![], Default::default());
            f.write_all(&b)?;
            json!(f.finish()?)
        }
        _ => bail!("unknown"),
    })
}
fn request(url: &str, opts: &str, deadline: Instant) -> Result<Value> {
    let v: Value = serde_json::from_str(opts)?;
    let method = v["method"]
        .as_str()
        .unwrap_or("GET")
        .to_uppercase()
        .parse()?;
    let mut req = client().request(method, http_url(url)?);
    if let Some(headers) = v["headers"].as_object() {
        for (k, val) in headers {
            req = req.header(k, txt(val))
        }
    }
    if let Some(body) = v.get("body").filter(|x| !x.is_null()) {
        req = if body.is_string() {
            req.body(txt(body))
        } else {
            req.json(body)
        }
    } else if let Some(form) = v.get("form").or(v.get("formData")) {
        req = req.form(form)
    }
    let timeout = v["timeout"].as_u64().filter(|n| *n > 0).unwrap_or(15000);
    let mut res = req
        .timeout(
            Duration::from_millis(timeout).min(deadline.saturating_duration_since(Instant::now())),
        )
        .send()?;
    let headers: serde_json::Map<_, _> = res
        .headers()
        .iter()
        .map(|(k, v)| (k.to_string(), json!(v.to_str().unwrap_or_default())))
        .collect();
    let mut raw = vec![];
    res.by_ref().take(MAX + 1).read_to_end(&mut raw)?;
    ensure!(raw.len() as u64 <= MAX, "响应过大");
    let body = serde_json::from_slice::<Value>(&raw)
        .unwrap_or_else(|_| json!(String::from_utf8_lossy(&raw)));
    Ok(
        json!({"statusCode":res.status().as_u16(),"statusMessage":res.status().canonical_reason(),"headers":headers,"bytes":raw.len(),"body":body,"raw":raw}),
    )
}
// Minimal adapter for LX's JS plugin ABI. No file, shell or application APIs are exposed.
const ADAPTER: &str = r#"
const console={log(){},info(){},warn(){},error(){},debug(){}};
let provider,platforms,answer,failed,seq=0,timers=new Map();
function setTimeout(f,n,...args){let id=++seq;timers.set(id,{f,args,at:Date.now()+(+n||0)});return id}
function setInterval(f,n,...args){const id=setTimeout(f,n,...args);timers.get(id).period=Math.max(1,+n||0);return id}
function clearTimeout(id){timers.delete(id)}
const clearInterval=clearTimeout;
function tick(){for (const [i,t] of timers) if(t.at<=Date.now()){if(t.period)t.at=Date.now()+t.period;else timers.delete(i);t.f(...t.args);return true}return false}
function helper(op){return (...args)=>{
 const v=JSON.parse(nativeUtil(op,JSON.stringify(args.map(x=>ArrayBuffer.isView(x)?Array.from(x):x instanceof ArrayBuffer?Array.from(new Uint8Array(x)):x))));
 if(v===null)throw Error(op);
 return Array.isArray(v)?Uint8Array.from(v):v
}}
globalThis.lx={env:"desktop",version:"2.0.0",currentScriptInfo:info,
 EVENT_NAMES:{request:"request",inited:"inited",updateAlert:"updateAlert"},
 async on(event,cb){if(event==="request")provider=cb},
 async send(event,v){if(event==="inited")platforms=v.sources},
 request(url,opts,cb){let id=setTimeout(()=>{
 const r=JSON.parse(nativeRequest(String(url),JSON.stringify(opts||{})));
 if(!r)return cb(Error("request failed"),null,null);
 r.raw=Uint8Array.from(r.raw);cb(null,r,r.body)
 },0);return ()=>clearTimeout(id)},
 utils:{crypto:{md5:helper("md5"),aesEncrypt:helper("aesEncrypt"),rsaEncrypt:helper("rsaEncrypt"),randomBytes:helper("randomBytes")},
 buffer:{from:helper("from"),bufToString:helper("bufToString")},zlib:{inflate:async b=>helper("inflate")(b),deflate:async b=>helper("deflate")(b)}}
};
"#;
pub fn execute(
    src: &Source,
    song: Option<&Song>,
    limit: Duration,
    cancel: Arc<AtomicBool>,
) -> Result<String> {
    let until = Instant::now() + limit;
    let rt = Runtime::new()?;
    rt.set_memory_limit(96 * 1024 * 1024);
    rt.set_max_stack_size(1024 * 1024);
    let check = cancel.clone();
    rt.set_interrupt_handler(Some(Box::new(move || {
        Instant::now() > until || check.load(Ordering::Relaxed)
    })));
    let context = JsContext::full(&rt)?;
    context.with(|ctx|->Result<String>{
 let global=ctx.globals();
 let mut meta=src.meta.clone();meta["rawScript"]=json!(src.code.as_str());
 global.set("info",ctx.json_parse(meta.to_string())?)?;
 global.set("nativeRequest",Function::new(ctx.clone(),move |url:String,opts:String|request(&url,&opts,until).unwrap_or(Value::Null).to_string())?)?;
 global.set("nativeUtil",Function::new(ctx.clone(),|op:String,data:String|serde_json::from_str(&data).ok().and_then(|v|util(&op,&v).ok()).unwrap_or(Value::Null).to_string())?)?;
 ctx.eval::<(),_>(ADAPTER)?;
 ctx.eval::<(),_>(src.code.as_bytes()).catch(&ctx).map_err(|e|anyhow!("音源初始化异常 {e}"))?;
 let mut started=false;
 loop{
 ensure!(Instant::now()<until&&!cancel.load(Ordering::Relaxed),"解析超时或已取消");
 if !started&&ctx.eval::<bool,_>("!!platforms && !!provider")?{
 let Some(t)=song else{return Ok(ctx.eval("JSON.stringify(platforms)")?)};
 let mut info=t.info.clone();
 let source=txt(&info["source"]);
 let mut quality=t.quality.clone();
 let caps:Value=serde_json::from_str(&ctx.eval::<String,_>("JSON.stringify(platforms)")?)?;
 ensure!(!caps[&source].is_null(),"当前源不支持该平台");
 let allowed=rows(&caps[&source]["qualitys"]);
 ensure!(quality=="auto"||allowed.is_empty()||allowed.iter().any(|v|v==&quality),"音源不支持该音质");
 if quality=="auto"{
 quality=["320k","128k","flac","flac24bit"].into_iter().find(|q|qualities(&info).contains(q)&&(allowed.is_empty()||allowed.iter().any(|v|v==*q))).context("不支持该音质")?.into();
 }
 if let Some(hash)=rows(&info["types"]).iter().find(|x|x["type"]==quality).and_then(|x|x["hash"].as_str()).filter(|h|!h.is_empty()).map(String::from){info["hash"]=json!(hash)}
 info["quality"]=json!(quality);
 global.set("input",ctx.json_parse(json!({"source":source,"action":"musicUrl","info":{"type":quality,"musicInfo":info}}).to_string())?)?;
 ctx.eval::<(),_>("Promise.resolve().then(()=>provider(input)).then(v=>answer=typeof v==='string'?v:v?.url||'',()=>failed=true)")?;
 started=true;
 }
 if started&&ctx.eval::<bool,_>("!!failed||answer!==undefined")?{
 let url=ctx.eval::<String,_>("answer||''")?;
 http_url(&url)?;return Ok(url)
 }
 if !ctx.execute_pending_job()&&!ctx.eval::<bool,_>("tick()")?{
 ensure!(ctx.eval::<bool,_>("timers.size>0")?,"音源没有返回可用地址");
 thread::sleep(Duration::from_millis(4));
 }
 }
 })
}
pub fn resolve(
    t: &Song,
    sources: &[Source],
    start: usize,
    stop: Arc<AtomicBool>,
) -> Result<(String, usize, String)> {
    let mut options = Vec::new();
    if let Some(s) = sources.iter().find(|s| s.id == t.script) {
        options.push(s.clone())
    }
    for (n, code) in FALLBACKS.iter().enumerate() {
        options.push(Source::new(&format!("fallback{n}"), code.to_string())?)
    }
    let preview = t.quality == "auto";
    for (idx, s) in options.iter().enumerate().skip(start) {
        let mut item = t.clone();
        let mut choices = if preview {
            ["320k", "128k", "flac", "flac24bit"]
                .into_iter()
                .filter(|v| qualities(&t.info).contains(v))
                .collect::<Vec<_>>()
        } else {
            vec![t.quality.as_str()]
        };
        if preview {
            choices.truncate(if choices.starts_with(&["320k", "128k"]) {
                2
            } else {
                1
            })
        }
        let deadline = Instant::now() + Duration::from_secs(if preview { 9 } else { 18 });
        for quality in choices {
            ensure!(!stop.load(Ordering::Relaxed), "已取消");
            item.quality = quality.into();
            if let Ok(url) = execute(
                s,
                Some(&item),
                deadline.saturating_duration_since(Instant::now()),
                stop.clone(),
            ) {
                return Ok((url, idx + 1, quality.into()));
            }
        }
    }
    bail!("暂无可用地址，请重试或切换音源")
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn init() {
        for (i, code) in std::iter::once(SEED).chain(FALLBACKS).enumerate() {
            let src = Source::new("test", code.into()).unwrap();
            let out = execute(&src, None, Duration::from_secs(10), Default::default())
                .unwrap_or_else(|e| panic!("source {i}: {e}"));
            assert!(out.contains("musicUrl"));
        }
    }
}
