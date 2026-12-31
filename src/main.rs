#![cfg_attr(not(test), windows_subsystem = "windows")]
mod app_icon;
mod art;
mod board;
mod desktop;
use board::{Board, Origin};
use griddesk_preview::Catalog;
mod graphics;
mod icons;
mod input;
mod layout;
mod view;
mod window;

use layout::*;
use windows::{
    Win32::{
        System::{Com::*, Console::*},
        UI::{HiDpi::*, WindowsAndMessaging::*},
    },
    core::{PCWSTR, w},
};
type Outcome = std::result::Result<(), Box<dyn std::error::Error>>;
const HELP:&str="GridDesk 2.0 desktop trial
  griddesk.exe                       Open application management
  griddesk.exe --style       Customize card appearance
  griddesk.exe --login       Start saved desktop in the background
  griddesk.exe --startup-status  Read login registration
  griddesk.exe --desktop     Apply live cards with recovery helper
  griddesk.exe --restore     Exit and restore prior desktop icons
  griddesk.exe --apps        Open app choices
  griddesk.exe --portable    Review portable software and game folders
  griddesk.exe --scenes      Manage scenes and weather
  griddesk.exe --desktop-test  Test hidden panes without switching
  griddesk.exe --local               Read-only Desktop + Downloads
  griddesk.exe --demo                Synthetic file browser
  griddesk.exe --plan FILE.json      Preview a CLI grouping plan
  griddesk.exe --layout              Print the default DIP geometry
  griddesk.exe --smoke [--local]     Check an invisible test window
  griddesk.exe --render FILE.png [media|docs|folders|packages] [--card] [--flat] [--count=5|6|8] [--scale=100|125|150|175|200|250] [--source=all|desktop|downloads] [--mood=0|1|2] [--tint=0..5] [--opacity=25..95] [--min] [--demo | --plan=FILE.json | --scenes]
Use a new path. Rendering never overwrites an existing file.";

fn render(args: &[String]) -> Outcome {
    let path = std::path::Path::new(args.first().ok_or(HELP)?);
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
    {
        return Err("Expected a .png path".into());
    }
    let mut s = State::default();
    let mut scale = 200;
    let mut only = false;
    let mut compact = false;
    for arg in &args[1..] {
        match arg.as_str() {
            "media" => s.page = Page::Media,
            "docs" => s.page = Page::Docs,
            "folders" => s.page = Page::Folders,
            "packages" => s.page = Page::Packages,
            "--demo" => {
                s.board = Some(Board::new(Catalog::demo(), Origin::Demo));
                s.browsing = true;
            }
            a if a.starts_with("--plan=") => {
                s.board = Some(Board::new(
                    Catalog::from_file(std::path::Path::new(&a[7..]))?,
                    Origin::Plan,
                ));
                s.browsing = true;
            }
            "--files" => {
                let mut m = desktop::manager::Manager::panel_example()?;
                m.demo_files();
                s.manager = Some(m);
                s.managing = true;
            }
            "--portable" => {
                let mut m = desktop::manager::Manager::panel_example()?;
                m.demo_portable();
                s.manager = Some(m);
                s.managing = true;
            }
            "--move" => {
                let mut m = desktop::manager::Manager::picker_example()?;
                m.focus_member("ChatGPT")?;
                s.manager = Some(m);
                s.managing = true;
            }
            "--home" | "--general" | "--layout-settings" | "--appearance" => {
                s.manager = Some(if arg == "--home" {
                    desktop::manager::Manager::picker_example()?
                } else {
                    desktop::manager::Manager::panel_example()?
                });
                let cmd = match arg.as_str() {
                    "--general" => desktop::manager::Cmd::System,
                    "--layout-settings" => desktop::manager::Cmd::Layout,
                    "--appearance" => desktop::manager::Cmd::Appearance,
                    _ => desktop::manager::Cmd::Open,
                };
                desktop::manager::handle(&mut s, cmd);
            }
            "--scenes" => {
                s.manager = Some(desktop::manager::Manager::panel_example()?);
                s.managing = true;
            }
            "--flat" => s.style.grouped = false,
            "--card" => only = true,
            "--min" => compact = true,
            "--source=all" => s.source = 0,
            "--source=desktop" => s.source = 1,
            "--source=downloads" => s.source = 2,
            a if a.starts_with("--count=") => s.count = a[8..].parse()?,
            a if a.starts_with("--scale=") => scale = a[8..].parse::<u32>()?,
            a if a.starts_with("--mood=") => s.mood = a[7..].parse()?,
            a if a.starts_with("--tint=") => s.style.tint = a[7..].parse()?,
            a if a.starts_with("--opacity=") => {
                let opacity = a[10..].parse::<i32>()?;
                if !(25..=95).contains(&opacity) {
                    return Err(HELP.into());
                }
                s.style.set(Metric::Opacity, opacity);
            }
            _ => return Err(HELP.into()),
        }
    }
    if only && s.browsing
        || s.managing && (only || s.browsing)
        || !matches!(s.count, 5 | 6 | 8)
        || s.mood > 2
        || s.style.tint >= TINTS.len()
        || !matches!(scale, 100 | 125 | 150 | 175 | 200 | 250)
        || s.page == Page::Media && s.source != 0
    {
        return Err(HELP.into());
    }
    let (width, height) = if only {
        (416., 302.)
    } else if compact {
        (MIN_W, MIN_H)
    } else {
        (WIDTH, HEIGHT)
    };
    let width = if s.manager.is_some() {
        width + desktop::manager::RAIL
    } else {
        width
    };
    let dpi = scale as f32 / 100.;
    graphics::export(
        path,
        (width * dpi).round() as u32,
        (height * dpi).round() as u32,
        dpi * 96.,
        |p| {
            view::frame(p, &s, width, height, only)?;
            Ok(())
        },
    )?;
    println!("Rendered {} at {}%", path.display(), scale);
    Ok(())
}
fn execute(args: &[String]) -> Outcome {
    match args.first().map(String::as_str) {
        Some("--control") => println!("{}", desktop::control::run(&args[1..])?),
        None | Some("--style") => window::run(false, None)?,
        Some("--demo") if args.len() == 1 => {
            window::run(false, Some(Board::new(Catalog::demo(), Origin::Demo)))?
        }
        Some("--local") if args.len() == 1 => window::run(false, Some(Board::load(Origin::Home)))?,
        Some("--plan") if args.len() == 2 => window::run(
            false,
            Some(Board::new(
                Catalog::from_file(std::path::Path::new(&args[1]))?,
                Origin::Plan,
            )),
        )?,
        Some("--help" | "-h") => println!("{HELP}"),
        Some("--version") => println!("GridDesk {}", env!("CARGO_PKG_VERSION")),
        Some("--render") => render(&args[1..])?,
        Some("--smoke") if args.len() == 1 => window::run(true, None)?,
        Some("--smoke") if args.len() == 2 && args[1] == "--local" => {
            window::run(true, Some(Board::load(Origin::Home)))?
        }
        Some("--layout") => {
            let s = State::default();
            let card = Card::new(&s, stage(WIDTH, HEIGHT));
            println!(
                "{}x{} DIP, {} sections",
                card.outer.w,
                card.outer.h,
                card.sections.len()
            );
            for c in card.cells {
                let b = c.icon(&s.style);
                println!(
                    "{}: {:.1}, {:.1}",
                    s.page.names()[c.id],
                    b.cx() - card.outer.x,
                    b.cy() - card.outer.y
                );
            }
        }
        Some(
            "--apps" | "--pending" | "--scenes" | "--portable" | "--desktop" | "--login"
            | "--startup-status" | "--layout-proof" | "--desktop-inspect" | "--test-guard"
            | "--desktop-test" | "--restore-guard" | "--restore" | "--menu-test" | "--steam-status"
            | "--weather-test" | "--desktop-status",
        ) => desktop::mode(args)?,
        _ => return Err(HELP.into()),
    }
    Ok(())
}
fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    unsafe {
        if !args.is_empty() && args[0] != "--control" {
            let _ = AttachConsole(ATTACH_PARENT_PROCESS);
        }
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let result = match unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok() } {
        Err(e) => Err(e.into()),
        Ok(()) => {
            let r = execute(&args);
            unsafe { CoUninitialize() };
            r
        }
    };
    if let Err(e) = result {
        if args.is_empty()
            || matches!(
                args[0].as_str(),
                "--desktop"
                    | "--restore"
                    | "--style"
                    | "--apps"
                    | "--portable"
                    | "--local"
                    | "--pending"
                    | "--scenes"
            )
        {
            let msg: Vec<u16> = format!("无法完成操作。{e}")
                .encode_utf16()
                .chain(Some(0))
                .collect();
            unsafe {
                MessageBoxW(None, PCWSTR(msg.as_ptr()), w!("GridDesk 2.0"), MB_ICONERROR);
            }
        } else {
            eprintln!("{e}");
        }
        std::process::exit(1);
    }
}
