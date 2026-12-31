use super::{DResult, data::*, wide};
use std::{collections::BTreeSet, path::Path};
use windows::{
    Win32::{
        System::{Com::*, Registry::*},
        UI::Shell::*,
    },
    core::{PCWSTR, PWSTR, w},
};

pub(super) fn suggest_sub(cat: &str, title: &str) -> &'static str {
    let name = title.to_lowercase();
    let rules: &[(&str, &str)] = match cat {
        "AI 助手" => &[
            ("插件工具", "cc switch|cockpit"),
            ("Agent 平台", "workbuddy|zcode|z code|codex|openclaw"),
            ("AI 编程", "cursor|antigravity|windsurf"),
            ("本地模型", "lm studio|ollama|jan.ai|open webui"),
            ("对话助手", "claude|chatgpt|deepseek|gemini|豆包|千问|元宝"),
        ],
        "日常办公" => &[
            ("文档与协作", "notion|腾讯文档|飞书|坚果云|网盘"),
            (
                "Office",
                "word|wps|visio|outlook|excel|powerpoint|onenote|office",
            ),
            ("课程与学习", "cctalk|小鹅通"),
        ],
        "社交通讯" => &[
            ("游戏语音", "黑盒语音|kook|oops|discord"),
            ("工作与会议", "会议|teams|飞书|zoom|钉钉"),
            ("日常聊天", "微信|qq|telegram|wechat|weixin"),
        ],
        "影音娱乐" => &[
            ("音乐", "音乐|music|spotify|k歌"),
            ("视频", "抖音|bilibili|哔哩|youtube|potplayer|vlc"),
        ],
        "系统工具" => &[
            ("硬件与驱动", "nvidia|amd|afterburner|rivatuner|hwinfo"),
            ("文件管理", "everything|rustyfiles|bandizip|7-zip"),
            ("网络工具", "clash|vpn"),
        ],
        "游戏插件" => &[
            ("模组管理", "vortex|mod manager"),
            ("控制与显示", "dlss|borderless|controller"),
        ],
        _ => &[],
    };
    rules
        .iter()
        .find(|(_, p)| p.split('|').any(|s| name.contains(s)))
        .map_or("", |(n, _)| *n)
}
fn add(lib: &mut Library, title: String, path: String, manual: bool) {
    let cat = guess(&title);
    lib.apps.push(App {
        id: format!(
            "{}:{}",
            if manual { "manual" } else { "installed" },
            path.to_lowercase()
        ),
        sub: suggest_sub(cat, &title).into(),
        title,
        path,
        category: cat.into(),
        pending: true,
    });
}
pub(super) fn manual(lib: &mut Library, paths: &BTreeSet<String>) {
    for path in paths {
        if !launchable(path) || lib.apps.iter().any(|a| a.path.eq_ignore_ascii_case(path)) {
            continue;
        }
        if let Some(title) = Path::new(path).file_stem().and_then(|v| v.to_str()) {
            add(lib, title.into(), path.clone(), true);
        }
    }
}
fn display(item: &IShellItem, mode: SIGDN) -> Option<String> {
    unsafe {
        let p = item.GetDisplayName(mode).ok()?;
        let text = p.to_string();
        CoTaskMemFree(Some(p.as_ptr().cast()));
        text.ok()
    }
}
fn packaged(mut push: impl FnMut(String, String)) -> windows::core::Result<()> {
    unsafe {
        let shell: IShellItem = SHCreateItemFromParsingName(w!("shell:AppsFolder"), None)?;
        let items: IEnumShellItems = shell.BindToHandler(None, &BHID_EnumItems)?;
        for _ in 0..4096 {
            let mut a = [None];
            items.Next(&mut a, None)?;
            let Some(v) = a[0].take() else { break };
            if let Some(id) = display(&v, SIGDN_PARENTRELATIVEPARSING)
                && id.contains('!')
                && let Some(name) = display(&v, SIGDN_NORMALDISPLAY)
            {
                let path = format!("shell:AppsFolder\\{id}");
                if shell_app(&path) {
                    push(name, path);
                }
            }
        }
    }
    Ok(())
}
fn value(key: HKEY, name: &str) -> Option<String> {
    let mut bytes = [0u16; 2048];
    let mut len = 4096;
    let n = wide(name);
    unsafe {
        RegGetValueW(
            key,
            None,
            PCWSTR(n.as_ptr()),
            RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ,
            None,
            Some(bytes.as_mut_ptr().cast()),
            Some(&mut len),
        )
        .ok()
        .ok()?;
    }
    String::from_utf16(&bytes[..bytes.iter().position(|n| *n == 0)?]).ok()
}
fn registered(mut push: impl FnMut(String, String)) {
    for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        for flag in [KEY_WOW64_64KEY, KEY_WOW64_32KEY] {
            for area in ["App Paths", "Uninstall"] {
                let base = wide(&format!(
                    r"Software\Microsoft\Windows\CurrentVersion\{area}"
                ));
                let mut key = HKEY::default();
                unsafe {
                    if RegOpenKeyExW(root, PCWSTR(base.as_ptr()), None, KEY_READ | flag, &mut key)
                        .is_err()
                    {
                        continue;
                    }
                    for ix in 0..4096 {
                        let mut buf = [0u16; 512];
                        let mut cap = 512;
                        if RegEnumKeyExW(
                            key,
                            ix,
                            Some(PWSTR(buf.as_mut_ptr())),
                            &mut cap,
                            None,
                            None,
                            None,
                            None,
                        )
                        .is_err()
                        {
                            break;
                        }
                        let mut sub = HKEY::default();
                        if RegOpenKeyExW(key, PCWSTR(buf.as_ptr()), None, KEY_READ | flag, &mut sub)
                            .is_err()
                        {
                            continue;
                        }
                        let un = area == "Uninstall";
                        let raw = value(sub, if un { "DisplayIcon" } else { "" });
                        let title = if un { value(sub, "DisplayName") } else { None };
                        let _ = RegCloseKey(sub);
                        let Some(raw) = raw else { continue };
                        let raw = raw.trim();
                        let path = raw
                            .rsplit_once(',')
                            .filter(|(_, s)| s.trim().parse::<i32>().is_ok())
                            .map_or(raw, |(p, _)| p)
                            .trim()
                            .trim_matches('"');
                        if !path.to_ascii_lowercase().ends_with(".exe")
                            || !matches!(path.as_bytes().get(1..3), Some(b":\\"))
                        {
                            continue;
                        }
                        let Some(stem) = Path::new(path).file_stem().and_then(|s| s.to_str())
                        else {
                            continue;
                        };
                        if noise(stem)
                            || matches!(
                                stem.to_lowercase().as_str(),
                                "msiexec"
                                    | "cmd"
                                    | "rundll32"
                                    | "setup"
                                    | "update"
                                    | "install"
                                    | "regsvr32"
                                    | "squirrel"
                            )
                        {
                            continue;
                        }
                        if un && title.is_none() {
                            continue;
                        }
                        push(title.unwrap_or_else(|| stem.to_string()), path.to_string());
                    }
                    let _ = RegCloseKey(key);
                }
            }
        }
    }
}
pub(super) fn installed(
    lib: &mut Library,
    paths: &mut BTreeSet<String>,
    titles: &mut BTreeSet<String>,
) {
    let mut push = |title: String, path: String| {
        if title.is_empty()
            || noise(&title)
            || titles.contains(&title.to_lowercase())
            || paths.contains(&path.to_lowercase())
            || !launchable(&path)
        {
            return;
        }
        titles.insert(title.to_lowercase());
        paths.insert(path.to_lowercase());
        add(lib, title, path, false);
    };
    let _ = packaged(&mut push);
    registered(push);
}
pub(super) fn dialog(mode: &str) -> DResult<Option<String>> {
    unsafe {
        let save = mode == "save";
        let apps = mode == "apps";
        let d: IFileDialog = if save {
            CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)?
        } else {
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?
        };
        let filter = if apps {
            Common::COMDLG_FILTERSPEC {
                pszName: w!("应用与快捷方式"),
                pszSpec: w!("*.exe;*.lnk;*.appref-ms;*.url"),
            }
        } else {
            Common::COMDLG_FILTERSPEC {
                pszName: w!("GridDesk 配置"),
                pszSpec: w!("*.json"),
            }
        };
        if mode == "folder" {
            d.SetOptions(
                d.GetOptions()?
                    | FOS_FORCEFILESYSTEM
                    | FOS_DONTADDTORECENT
                    | FOS_PICKFOLDERS
                    | FOS_PATHMUSTEXIST,
            )?;
        } else {
            d.SetFileTypes(&[filter])?;
            d.SetOptions(
                d.GetOptions()?
                    | FOS_FORCEFILESYSTEM
                    | FOS_DONTADDTORECENT
                    | FOS_NODEREFERENCELINKS,
            )?;
        }
        if save {
            d.SetDefaultExtension(w!("json"))?;
            d.SetFileName(w!("GridDesk-backup.json"))?;
        }
        if let Err(e) = d.Show(Some(
            windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow(),
        )) {
            if e.code().0 as u32 == 0x800704c7 {
                return Ok(None);
            }
            return Err(e.into());
        }
        Ok(display(&d.GetResult()?, SIGDN_FILESYSPATH))
    }
}
