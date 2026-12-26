#![cfg_attr(not(test), windows_subsystem = "windows")]
use anyhow::{Context, Result, anyhow, bail, ensure};
use reqwest::blocking::{Client, RequestBuilder};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
mod search;
mod storage;
use search::*;
use storage::*;
fn rows(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or(&[])
}
fn txt(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        _ => v.to_string(),
    }
}
fn client() -> &'static Client {
    static CLIENT: std::sync::OnceLock<Client> = std::sync::OnceLock::new();
    CLIENT.get_or_init(|| {
        Client::builder()
            .user_agent("LXMusicNASDownloader/1.0.0")
            .connect_timeout(Duration::from_secs(8))
            .timeout(Duration::from_secs(15))
            .build()
            .unwrap()
    })
}
fn request_json(req: RequestBuilder) -> Result<Value> {
    Ok(req.send()?.error_for_status()?.json()?)
}
fn http_url(s: &str) -> Result<reqwest::Url> {
    let u = reqwest::Url::parse(s)?;
    ensure!(
        matches!(u.scheme(), "http" | "https") && u.username().is_empty() && u.password().is_none(),
        "无效的 HTTP 地址"
    );
    Ok(u)
}
mod app;
#[cfg(test)]
mod checks;
mod media;
mod nas;
mod runtime;
mod ui;
mod update;
fn main() {
    if std::env::args_os().nth(1).is_some_and(|v| v == "--replace")
        && let Some(target) = std::env::args_os().nth(2)
    {
        if let Err(e) = update::replace(Path::new(&target)) {
            rfd::MessageDialog::new()
                .set_title("更新未完成")
                .set_description(e.to_string())
                .show();
        }
        return;
    }
    media::init();
    let logo = image::load_from_memory(include_bytes!("../brand.ico"))
        .unwrap()
        .to_rgba8();
    let icon = eframe::egui::IconData {
        width: logo.width(),
        height: logo.height(),
        rgba: logo.into_raw(),
    };
    let opts = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("洛雪音乐下载器 · Rust")
            .with_decorations(false)
            .with_inner_size([1240., 820.])
            .with_min_inner_size([980., 680.])
            .with_icon(icon),
        ..Default::default()
    };
    if let Err(e) = eframe::run_native(
        "Luoxue Rust",
        opts,
        Box::new(|cc| Ok(Box::new(ui::create(cc)))),
    ) {
        rfd::MessageDialog::new()
            .set_title("启动失败")
            .set_description(e.to_string())
            .show();
    }
}
