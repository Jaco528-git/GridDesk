//! Weather uses only the city chosen by the user, never a device position.
//! Network work and JSON parsing stay off the desktop message loop.
use super::{DResult, local, read_json, wide, write_json};
use serde::{Deserialize, Serialize};
use std::{
    ffi::c_void,
    ptr,
    sync::mpsc::{self, Receiver, TryRecvError},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use windows::{
    Win32::{Networking::WinHttp::*, System::SystemInformation::GetLocalTime},
    core::{PCWSTR, w},
};
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Config {
    pub online: bool,
    pub city: String,
}
impl Config {
    pub fn enabled(&self) -> bool {
        self.online
            && !self.city.trim().is_empty()
            && self.city.chars().count() <= 60
            && !self.city.chars().any(char::is_control)
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
    city: String,
    degree: i16,
    code: u8,
    at: u64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Display {
    pub text: String,
    pub code: Option<u8>,
    pub stale: bool,
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn sky(code: u8) -> &'static str {
    match code {
        0 => "晴",
        1 | 2 => "多云",
        3 => "阴",
        45 | 48 => "雾",
        51..=57 => "毛毛雨",
        61..=67 => "雨",
        71..=77 | 85 | 86 => "雪",
        80..=82 => "阵雨",
        95..=99 => "雷雨",
        _ => "",
    }
}
fn date() -> String {
    let t = unsafe { GetLocalTime() };
    let days = ["日", "一", "二", "三", "四", "五", "六"];
    format!(
        "{}月{}日  周{}",
        t.wMonth,
        t.wDay,
        days[t.wDayOfWeek as usize % 7]
    )
}
impl Report {
    fn age(&self) -> u64 {
        now().checked_sub(self.at).unwrap_or(u64::MAX)
    }
    fn display(&self) -> Display {
        let stale = self.age() > 4200;
        Display {
            text: format!(
                "{}  {}° {}{}",
                self.city,
                self.degree,
                sky(self.code),
                if stale { " · 缓存" } else { "" }
            ),
            code: Some(self.code),
            stale,
        }
    }
}
struct Http(*mut c_void);
impl Http {
    fn check(h: *mut c_void) -> DResult<Self> {
        if h.is_null() {
            return Err(windows::core::Error::from_thread().into());
        }
        Ok(Self(h))
    }
}
impl Drop for Http {
    fn drop(&mut self) {
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}
// Respect an explicitly configured local HTTP proxy when one is present.
// Never retain a proxy setting, ask for credentials, or skip HTTPS validation.
fn loopback_proxy(value: &str) -> Option<String> {
    let addr = value.trim().strip_prefix("http://")?.trim_end_matches('/');
    let (name, port) = addr.rsplit_once(':')?;
    if !matches!(name, "localhost" | "127.0.0.1" | "[::1]") || port.parse::<u16>().ok()? == 0 {
        return None;
    }
    Some(addr.to_owned())
}
fn request(host: &'static str, path: &str) -> DResult<Vec<u8>> {
    let server = wide(host);
    let uri = wide(path);
    unsafe {
        let proxy = std::env::var("HTTPS_PROXY")
            .ok()
            .and_then(|v| loopback_proxy(&v))
            .map(|v| wide(&v));
        let (access, host_proxy) = if let Some(ref value) = proxy {
            (WINHTTP_ACCESS_TYPE_NAMED_PROXY, PCWSTR(value.as_ptr()))
        } else {
            (WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null())
        };
        let session = Http::check(WinHttpOpen(
            w!("GridDesk/2.0"),
            access,
            host_proxy,
            PCWSTR::null(),
            0,
        ))?;
        WinHttpSetTimeouts(session.0, 8000, 10000, 8000, 13000)?;
        let connection = Http::check(WinHttpConnect(session.0, PCWSTR(server.as_ptr()), 443, 0))?;
        let req = Http::check(WinHttpOpenRequest(
            connection.0,
            w!("GET"),
            PCWSTR(uri.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            ptr::null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        WinHttpSetOption(
            Some(req.0),
            WINHTTP_OPTION_DISABLE_FEATURE,
            Some(&WINHTTP_DISABLE_REDIRECTS.to_ne_bytes()),
        )?;
        WinHttpSendRequest(req.0, None, None, 0, 0, 0)?;
        WinHttpReceiveResponse(req.0, ptr::null_mut())?;
        let mut code = 0u32;
        let mut n = 4u32;
        WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&raw mut code).cast()),
            &mut n,
            ptr::null_mut(),
        )?;
        if code != 200 {
            return Err(format!("天气服务 HTTP {code}").into());
        }
        let mut body = vec![];
        loop {
            let mut bytes = [0u8; 4096];
            WinHttpReadData(req.0, bytes.as_mut_ptr().cast(), bytes.len() as u32, &mut n)?;
            if n == 0 {
                break;
            }
            if body.len() + n as usize > 131072 {
                return Err("天气响应过长".into());
            }
            body.extend_from_slice(&bytes[..n as usize]);
        }
        Ok(body)
    }
}
fn escaped(city: &str) -> String {
    let mut s = String::new();
    for b in city.as_bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(b) {
            s.push(*b as char)
        } else {
            use std::fmt::Write;
            let _ = write!(s, "%{b:02X}");
        }
    }
    s
}
#[derive(Deserialize)]
struct Location {
    latitude: f64,
    longitude: f64,
}
#[derive(Deserialize)]
struct Geocoding {
    #[serde(default)]
    results: Vec<Location>,
}
fn coordinates(raw: &[u8]) -> DResult<Location> {
    let results: Geocoding = serde_json::from_slice(raw)?;
    let city = results.results.into_iter().next().ok_or("未找到城市")?;
    if !(-90.0..=90.0).contains(&city.latitude) || !(-180.0..=180.0).contains(&city.longitude) {
        return Err("无效城市坐标".into());
    }
    Ok(city)
}
fn parse(city: &str, raw: &[u8]) -> DResult<Report> {
    #[derive(Deserialize)]
    struct Current {
        temperature_2m: f64,
        weather_code: u8,
    }
    #[derive(Deserialize)]
    struct Response {
        current: Current,
    }
    let c = serde_json::from_slice::<Response>(raw)?.current;
    if !(-100.0..=75.0).contains(&c.temperature_2m) || c.weather_code > 99 {
        return Err("天气数据无效".into());
    }
    Ok(Report {
        city: city.into(),
        degree: c.temperature_2m.round() as i16,
        code: c.weather_code,
        at: now(),
    })
}
fn fetch(city: &str) -> DResult<Report> {
    let loc = coordinates(&request(
        "geocoding-api.open-meteo.com",
        &format!("/v1/search?count=1&language=zh&name={}", escaped(city)),
    )?)?;
    let path = format!(
        "/v1/forecast?latitude={}&longitude={}&current=temperature_2m,weather_code",
        loc.latitude, loc.longitude
    );
    parse(city, &request("api.open-meteo.com", &path)?)
}
pub fn verify(c: &Config) -> DResult<()> {
    if !c.enabled() {
        return Err("未启用联网天气".into());
    }
    let r = fetch(c.city.trim())?;
    write_json(&local()?.join("weather-cache.json"), &r)?;
    println!(
        "Open-Meteo OK temperature={} code={} condition={}",
        r.degree,
        r.code,
        sky(r.code)
    );
    Ok(())
}
type Reply = std::result::Result<Report, String>;
pub struct Weather {
    config: Config,
    report: Option<Report>,
    error: Option<String>,
    task: Option<Receiver<Reply>>,
    next: Instant,
    pub display: Display,
}
impl Weather {
    pub fn new(config: &Config) -> Self {
        let report = if config.enabled() {
            local()
                .ok()
                .and_then(|p| read_json::<Report>(&p.join("weather-cache.json")).ok())
                .filter(|r| {
                    r.city == config.city.trim()
                        && r.age() < 21600
                        && (-100..=75).contains(&r.degree)
                        && r.code <= 99
                })
        } else {
            None
        };
        let wait = report
            .as_ref()
            .map_or(0, |r| 3600u64.saturating_sub(r.age()));
        let next = Instant::now() + Duration::from_secs(wait);
        let mut w = Self {
            config: config.clone(),
            report,
            error: None,
            task: None,
            next,
            display: Display {
                text: String::new(),
                code: None,
                stale: false,
            },
        };
        w.display = w.label();
        w
    }
    fn label(&self) -> Display {
        if self.config.enabled()
            && let Some(r) = &self.report
            && r.age() < 21600
        {
            return r.display();
        }
        let text = if !self.config.enabled() {
            date()
        } else if let Some(e) = &self.error {
            if e.contains("未找到城市") {
                "未找到城市".into()
            } else {
                format!("{} · 天气暂不可用", self.config.city)
            }
        } else {
            format!("{} · 正在更新", self.config.city)
        };
        Display {
            text,
            code: None,
            stale: false,
        }
    }
    pub fn refresh(&mut self) {
        self.next = Instant::now();
    }
    pub fn tick(&mut self, c: &Config) -> bool {
        let previous = self.display.clone();
        if self.config != *c {
            *self = Self::new(c);
        }
        if let Some(rx) = &self.task {
            let result = match rx.try_recv() {
                Ok(result) => Some(result),
                Err(TryRecvError::Disconnected) => Some(Err("天气服务未响应".into())),
                Err(TryRecvError::Empty) => None,
            };
            if let Some(result) = result {
                self.task = None;
                let secs = match result {
                    Ok(r) => {
                        if let Ok(dir) = local() {
                            let _ = write_json(&dir.join("weather-cache.json"), &r);
                        }
                        self.report = Some(r);
                        self.error = None;
                        3600
                    }
                    Err(e) => {
                        self.error = Some(e);
                        600
                    }
                };
                self.next = Instant::now() + Duration::from_secs(secs);
            }
        }
        if self.task.is_none() && c.enabled() && self.next <= Instant::now() {
            let city = c.city.trim().to_string();
            let (tx, rx) = mpsc::channel();
            self.task = Some(rx);
            let _ = std::thread::Builder::new()
                .name("GridDesk weather".into())
                .spawn(move || {
                    let _ = tx.send(fetch(&city).map_err(|e| e.to_string()));
                });
        }
        self.display = self.label();
        self.display != previous
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn readings_and_encoding() {
        assert_eq!(
            loopback_proxy("http://127.0.0.1:8123/").as_deref(),
            Some("127.0.0.1:8123")
        );
        assert!(loopback_proxy("http://example.org:8123").is_none());
        assert_eq!(escaped("北京&x=1"), "%E5%8C%97%E4%BA%AC%26x%3D1");
        assert!(coordinates(br#"{}"#).is_err());
        assert!(coordinates(br#"{"results":[{"latitude":120,"longitude":3}]}"#).is_err());
        let r = parse(
            "城市",
            br#"{"current":{"temperature_2m":-3.7,"weather_code":2}}"#,
        )
        .unwrap();
        assert_eq!(r.display().text, "城市  -4° 多云");
        assert!(
            parse(
                "城市",
                br#"{"current":{"temperature_2m":null,"weather_code":0}}"#
            )
            .is_err()
        );
        assert_eq!(sky(96), "雷雨");
        assert_eq!(sky(71), "雪");
    }
    #[test]
    fn offline_never_launches_network() {
        let c = Config::default();
        let mut w = Weather::new(&c);
        w.tick(&c);
        assert!(w.task.is_none());
        assert!(w.display.text.contains("月"));
        assert!(
            !Config {
                online: true,
                city: " ".into()
            }
            .enabled()
        );
    }
}
