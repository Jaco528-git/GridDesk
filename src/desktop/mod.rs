//! GridDesk's real desktop mode. Neither the sample board nor a CLI snapshot is a launch source.
mod actions;
mod arrange;
mod backup;
pub mod control;
mod data;
mod discover;
mod fit;
mod flyout;
mod grid;
mod host;
mod layout;
pub mod manager;
mod paint;
mod portable;
mod proof;
mod screens;
mod session;
mod shell_menu;
mod startup;
mod steam;
#[cfg(test)]
mod tests;
mod weather;
use serde::{Serialize, de::DeserializeOwned};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
type DResult<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn local() -> DResult<PathBuf> {
    let home = std::env::var_os("USERPROFILE").ok_or("当前账户无用户目录")?;
    let path = PathBuf::from(home)
        .join("AppData")
        .join("Local")
        .join("GridDesk2");
    if !path.is_absolute() {
        return Err("配置路径无效".into());
    }
    Ok(path)
}
fn read_json<T: DeserializeOwned>(path: &Path) -> DResult<T> {
    let f = fs::File::open(path)?;
    if f.metadata()?.len() > 16 * 1024 * 1024 {
        return Err("配置文件过大".into());
    }
    Ok(serde_json::from_reader(std::io::BufReader::new(f))?)
}
fn write_json<T: Serialize>(path: &Path, value: &T) -> DResult<()> {
    fs::create_dir_all(path.parent().ok_or("路径无效")?)?;
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut f = fs::File::create_new(&tmp)?;
    f.write_all(&serde_json::to_vec(value)?)?;
    f.sync_all()?;
    drop(f);
    fs::rename(tmp, path)?;
    Ok(())
}
pub fn mode(args: &[String]) -> DResult<()> {
    match args.first().map(String::as_str) {
        Some("--apps" | "--pending" | "--scenes" | "--portable") => {
            Ok(crate::window::run(false, None)?)
        }
        Some("--desktop") => host::run(),
        Some("--startup-status") => {
            println!("startup={:?}", startup::status());
            Ok(())
        }
        Some("--login") => {
            // Explorer and the desktop Shell view can become available late at sign-in.
            for _ in 0..60 {
                if active() {
                    return Ok(());
                }
                if session::hidden().is_ok() && screens::read().is_ok() {
                    return host::login();
                }
                std::thread::sleep(std::time::Duration::from_secs(1));
            }
            Err("登录后桌面尚未就绪，已保留 Windows 桌面。".into())
        }
        Some("--menu-test") => host::verify_menus(),
        Some("--steam-status") => steam::inspect(),
        Some("--weather-test") => weather::verify(&data::Prefs::read()?.weather),
        Some("--layout-proof") => proof::render(args),
        Some("--desktop-inspect") => screens::inspect(),
        Some("--test-guard") => session::test_guard(),
        Some("--desktop-test") => host::offline(),
        Some("--restore-guard") if args.len() == 2 => session::guard(&args[1]),
        Some("--restore") => session::restore_request(),
        Some("--desktop-status") => {
            let map = screens::read()?;
            let lib = data::Library::load()?;
            let mut p = data::Prefs::read()?;
            let weather = weather::Weather::new(&p.weather);
            for i in 0..p.views.len() {
                p.scene = i;
                let g = lib.collect(&p)?;
                let panes = layout::plan(&g, &p, &lib, &crate::input::load(), &map)?;
                let mut cache = paint::Cache::new()?;
                let style = crate::input::load();
                let mut taken = vec![];
                for (c, (lay, pos)) in g.iter().zip(&panes) {
                    if !layout::free(&map, *pos, &taken) {
                        return Err("卡片位置冲突".into());
                    }
                    taken.push(*pos);
                    let f = paint::Frame {
                        group: c,
                        layout: lay,
                        style: &style,
                        scene: &p.view().name,
                        weather: &weather.display,
                        pending: lib.pending(&p),
                        scroll: 0.,
                        hover: None,
                        selection: &Default::default(),
                        marquee: None,
                        preview: None,
                        badge_name: None,
                        recycle_warning: false,
                        locked: false,
                    };
                    let pixels = f.pixels(&mut cache, &map, *pos)?;
                    if pixels.as_chunks::<4>().0.iter().all(|rgba| rgba[3] == 0) {
                        return Err("卡片画面为空".into());
                    }
                    println!(
                        "{} m{} {},{} {}x{}",
                        c.name, pos.monitor, pos.b.x, pos.b.y, pos.b.w, pos.b.h
                    );
                }
                println!("icons={:?}", cache.stats());
                println!(
                    "scene={} apps={} pending={} files={} cards={}",
                    i,
                    g.iter()
                        .filter(|v| !v.files)
                        .map(|v| v.items.len())
                        .sum::<usize>(),
                    lib.pending(&p),
                    g.iter()
                        .filter(|v| v.files)
                        .map(|v| v.items.len())
                        .sum::<usize>(),
                    g.len()
                );
            }
            println!("geometry={:?}", screens::read()?);
            println!(
                "host={} hidden={} conflict={}",
                session::current().is_some(),
                session::hidden()?,
                session::conflict().is_err()
            );
            Ok(())
        }
        _ => Err("未知运行模式".into()),
    }
}

pub fn active() -> bool {
    session::current().is_some() && !session::paused()
}
pub fn apply() -> DResult<()> {
    if session::tell(session::MSG_REFRESH) {
        return Ok(());
    }
    session::conflict()?;
    session::child(&["--desktop"])?;
    Ok(())
}
pub fn notify_error(text: &str) {
    actions::tell(text)
}
