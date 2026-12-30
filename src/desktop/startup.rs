//! Per-user login entry. Normal launches never register or change startup.
use super::{DResult, wide};
use windows::{
    Win32::{Foundation::*, System::Registry::*},
    core::{PCWSTR, w},
};

const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const NAME: PCWSTR = w!("GridDesk");

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum State {
    On,
    Off,
    Other,
    Unknown,
}
fn command(path: &str) -> DResult<String> {
    let cmd = format!("\"{path}\" --login");
    if path.is_empty()
        || path.contains(['"', '\r', '\n', '\0'])
        || cmd.encode_utf16().count() >= 260
    {
        return Err("请将 GridDesk 放在较短的本地路径后再开启自启。".into());
    }
    Ok(cmd)
}
fn current() -> DResult<String> {
    let path = std::env::current_exe()?;
    command(path.to_str().ok_or("程序路径无法识别")?)
}
fn status_at(key: PCWSTR, cmd: &str) -> State {
    let mut buf = [0u16; 1024];
    let mut size = std::mem::size_of_val(&buf) as u32;
    let code = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key,
            NAME,
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    if code == ERROR_FILE_NOT_FOUND {
        return State::Off;
    }
    if code != ERROR_SUCCESS {
        return State::Unknown;
    }
    let n = buf.iter().position(|&v| v == 0).unwrap_or(buf.len());
    let text = String::from_utf16_lossy(&buf[..n]);
    if text.eq_ignore_ascii_case(cmd) {
        State::On
    } else if text
        .to_ascii_lowercase()
        .ends_with("\\griddesk.exe\" --login")
        && text.starts_with('"')
    {
        State::Other
    } else {
        State::Unknown
    }
}
pub(super) fn status() -> State {
    current().map_or(State::Unknown, |cmd| status_at(RUN, &cmd))
}
fn set_at(key: PCWSTR, cmd: &str, on: bool) -> DResult<()> {
    let before = status_at(key, cmd);
    if before == State::Unknown || (!on && before == State::Other) {
        return Err("启动项不属于本程序或无法读取，未覆盖。".into());
    }
    let want = if on { State::On } else { State::Off };
    if before == want {
        return Ok(());
    }
    unsafe {
        if on {
            let data = wide(cmd);
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key,
                NAME,
                REG_SZ.0,
                Some(data.as_ptr().cast()),
                (data.len() * 2) as u32,
            )
            .ok()?;
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, key, NAME).ok()?;
        }
    }
    if status_at(key, cmd) != want {
        return Err("未能验证启动设置，请检查 Windows 启动应用。".into());
    }
    Ok(())
}
pub(super) fn set(on: bool) -> DResult<()> {
    set_at(RUN, &current()?, on)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn startup_command_quotes_the_executable_and_always_requests_silent_mode() {
        assert_eq!(
            command(r"C:\程序 文件\GridDesk.exe").unwrap(),
            r#""C:\程序 文件\GridDesk.exe" --login"#
        );
        assert!(command("a\"b").is_err());
        assert!(command(&"a".repeat(260)).is_err());
    }
    #[test]
    #[ignore = "writes only a temporary non-startup key under HKCU"]
    fn isolated_run_entry_roundtrip() {
        let id = unsafe { windows::Win32::System::Com::CoCreateGuid().unwrap() };
        let k = wide(&format!("Software\\GridDesk-Test-{id:?}"));
        let key = PCWSTR(k.as_ptr());
        let cmd = command(r"C:\Test Folder\GridDesk.exe").unwrap();
        assert_eq!(status_at(key, &cmd), State::Off);
        set_at(key, &cmd, true).unwrap();
        assert_eq!(status_at(key, &cmd), State::On);
        assert_eq!(status_at(key, "different"), State::Other);
        assert!(set_at(key, "different", false).is_err());
        set_at(key, &cmd, false).unwrap();
        assert_eq!(status_at(key, &cmd), State::Off);
        unsafe {
            RegDeleteKeyW(HKEY_CURRENT_USER, key).ok().unwrap();
        }
    }
}
