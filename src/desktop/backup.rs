use super::{DResult, data::*, local, read_json};
use crate::{input, layout::Style};
use std::path::{Path, PathBuf};
#[derive(serde::Serialize, serde::Deserialize)]
struct Saved {
    format: String,
    preferences: Prefs,
    appearance: String,
}
pub fn export(file: &Path, p: &Prefs, style: &Style) -> DResult<()> {
    let snapshot = Saved {
        format: "griddesk.settings.v1".into(),
        preferences: p.clone(),
        appearance: input::encode(style),
    };
    griddesk_preview::write_new(file, &serde_json::to_vec_pretty(&snapshot)?)?;
    Ok(())
}
pub fn before_change() -> DResult<PathBuf> {
    let folder = local()?.join("backups");
    std::fs::create_dir_all(&folder)?;
    let tag = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_millis();
    let out = folder.join(format!("settings-{tag}.json"));
    export(&out, &Prefs::read()?, &input::load())?;
    Ok(out)
}
pub fn import(file: &Path) -> DResult<(Prefs, Style)> {
    let raw: Saved = read_json(file)?;
    if raw.format != "griddesk.settings.v1" {
        return Err("仅支持 GridDesk 设置备份".into());
    }
    let mut p = raw.preferences.normalized()?;
    p.weather.online = false;
    let current = Prefs::read()?;
    if !p.portable_roots.is_subset(&current.portable_roots) {
        return Err("请先在便携扫描中确认备份包含的目录。".into());
    }
    if p.manual.iter().any(|path| !current.manual.contains(path)) {
        return Err("备份含本机未确认的应用路径，请先手动添加相应应用。".into());
    }
    for v in &p.views {
        if v.display.mode > 4
            || v.display.dock > 3
            || v.display.widths.values().any(|n| *n > 3)
            || v.display.groups.values().any(|n| *n > 3)
        {
            return Err("备份包含无效排版".into());
        }
    }
    let style = input::decode(&raw.appearance).ok_or("外观备份无效")?;
    Ok((p, style))
}
pub fn save(p: &Prefs, style: &Style) -> DResult<()> {
    let before = input::load();
    let changed = before != *style;
    if changed {
        input::save(style)?;
    }
    if let Err(e) = p.save() {
        if changed {
            input::save(&before)?;
        }
        return Err(e);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn snapshot_preserves_scene_settings() {
        let mut p = Prefs::default();
        p.login_scene = Some(p.views[1].key);
        p.view_mut().display.mode = 3;
        p.view_mut().display.hide_bar = true;
        p.view_mut()
            .display
            .widgets
            .insert("screen:tick".into(), (1, 32, 20));
        let saved = Saved {
            format: "griddesk.settings.v1".into(),
            preferences: p.clone(),
            appearance: input::encode(&Style::default()),
        };
        let r: Saved = serde_json::from_slice(&serde_json::to_vec(&saved).unwrap()).unwrap();
        assert_eq!(r.preferences.normalized().unwrap(), p);
        assert_eq!(input::decode(&r.appearance), Some(Style::default()));
        p.scene = 1;
        p.remove_current().unwrap();
        assert_eq!(p.login_scene, None);
    }
}
