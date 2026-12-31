//! Desktop configuration commands. No path from a plan can be launched or recycled.
use super::{DResult, backup, data::*, grid, layout, screens};
use griddesk_preview::{Catalog, Source};
use serde_json::{Value, json};
use std::path::Path;
pub(super) fn opaque(id: &str) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    id.hash(&mut h);
    format!("{:016x}", h.finish())
}
fn validate(s: &str) -> DResult<()> {
    if !griddesk_preview::valid_group(s) || s.starts_with('@') || s.chars().count() > 18 {
        return Err("分组名无效".into());
    }
    Ok(())
}
fn app_name(s: &str) -> DResult<()> {
    validate(s)?;
    if FILE_GROUPS.contains(&s) {
        return Err("名称与文件分类重复".into());
    }
    Ok(())
}
fn file_name(s: &str, p: &Prefs) -> DResult<()> {
    validate(s)?;
    if APP_GROUPS.contains(&s) || p.custom.contains(s) {
        return Err("名称与应用分类重复".into());
    }
    Ok(())
}
fn index(s: &str) -> DResult<usize> {
    s.parse::<usize>()?
        .checked_sub(1)
        .ok_or_else(|| "编号从 1 开始".into())
}
pub fn run(args: &[String]) -> DResult<Value> {
    let mut tokens = args.iter().map(String::as_str).collect::<Vec<_>>();
    let apply = tokens.last() == Some(&"--apply");
    if apply {
        tokens.pop();
    }
    let mut p = Prefs::read()?;
    let initial = p.clone();
    let mut style = crate::input::load();
    let original_style = style.clone();
    if let ["portable", "scan", path] = tokens.as_slice() {
        if apply {
            return Err("scan 只读，保存目录请用 add".into());
        }
        p.portable_roots.clear();
        super::portable::add(&mut p.portable_roots, path)?;
        let lib = Library::load_with(&p)?;
        return Ok(json!({"applied":false,"roots":lib.portable}));
    }
    let mut lib = Library::load_with(&p)?;
    let map = screens::read()?;
    let mut count = 1;
    let args = tokens.as_slice();
    match args {
        ["portable"] if !apply => return Ok(json!({"roots":lib.portable})),
        ["portable", op @ ("add" | "remove"), path] => {
            if *op == "add" {
                super::portable::add(&mut p.portable_roots, path)?;
            } else {
                if !p.portable_roots.remove(*path) {
                    return Err("目录未添加，请按清单中的路径移除".into());
                }
            }
            super::portable::scan(&mut lib, &p.portable_roots);
        }
        ["status"] => {
            return Ok(
                json!({"version":env!("CARGO_PKG_VERSION"),"current":p.view().name,"scenes":p.views.iter().map(|v|&v.name).collect::<Vec<_>>(),"apps":lib.apps.len(),"pending":lib.pending(&p),"monitors":map.list.len(),"running":super::active(),"paused":super::session::paused()}),
            );
        }
        ["apps"] => {
            let items=lib.apps.iter().map(|a|{
                let cat=lib.category(&p,a);
                let sub=p.view().subgroups.get(cat).and_then(|m|m.get(&a.id)).map_or_else(||if cat==a.category{a.sub.as_str()}else{""},String::as_str);
                json!({"id":opaque(&a.id),"title":a.title,"category":cat,"subgroup":sub,"shown":lib.show(&p,a)&&!p.view().hidden.contains(cat),"pending":a.pending&&!p.reviewed.contains(&a.id)})
            }).collect::<Vec<_>>();
            return Ok(json!({"scene":p.view().name,"items":items}));
        }
        ["files"] => {
            let v = p.view();
            let items=file_list(p.downloads.unwrap_or(lib.downloads))?.iter().map(|e|{
                let title=file_group(v,e);
                json!({"id":opaque(&e.id),"title":e.title,"source":e.source,"group":title,"shown":file_visible(v,v.origin(&lib),e)&&!v.hidden.contains(&title)})
            }).collect::<Vec<_>>();
            return Ok(json!({"scene":v.name,"items":items}));
        }
        ["backup", path] if !apply => {
            backup::export(Path::new(path), &p, &style)?;
            return Ok(json!({"saved":true}));
        }
        ["restore", path] => {
            (p, style) = backup::import(Path::new(path))?;
            if p.portable_roots != initial.portable_roots {
                lib = Library::load_with(&p)?;
            }
        }
        ["create", name] => p.create(name, false)?,
        ["switch", name] => {
            p.scene = p
                .views
                .iter()
                .position(|v| v.name == *name)
                .ok_or("场景不存在")?
        }
        ["group", name] | ["group", name, _] => {
            app_name(name)?;
            if !APP_GROUPS.contains(name) {
                p.custom.insert(name.to_string());
            }
            if let Some(s) = args.get(2) {
                validate(s)?;
                p.view_mut()
                    .named
                    .entry(name.to_string())
                    .or_default()
                    .insert(s.to_string());
            }
        }
        ["app", id, op] | ["app", id, op, _] => {
            let a = lib
                .apps
                .iter()
                .find(|a| opaque(&a.id) == *id)
                .ok_or("应用 ID 已失效")?;
            let cat = lib.category(&p, a).to_string();
            match (*op, args.get(3)) {
                ("show" | "hide", None) => {
                    if *op == "show" && p.view().hidden.contains(&cat) {
                        return Err("请先在应用管理中恢复隐藏的分类。".into());
                    }
                    p.choose(&a.id, *op == "show");
                }
                ("category", Some(title)) => {
                    app_name(title)?;
                    if !APP_GROUPS.contains(title) {
                        p.custom.insert(title.to_string());
                    }
                    p.categories.insert(a.id.clone(), title.to_string());
                }
                ("subgroup", Some(group)) => {
                    validate(group)?;
                    p.view_mut()
                        .subgroups
                        .entry(cat)
                        .or_default()
                        .insert(a.id.clone(), group.to_string());
                }
                ("auto", None) => {
                    p.categories.remove(&a.id);
                    for subs in p.view_mut().subgroups.values_mut() {
                        subs.remove(&a.id);
                    }
                }
                _ => return Err("未知应用操作".into()),
            }
        }
        ["file", id, op] | ["file", id, op, _] => {
            let items = file_list(p.downloads.unwrap_or(lib.downloads))?;
            let e = items
                .iter()
                .find(|f| opaque(&f.id) == *id)
                .ok_or("文件已变化，请重新盘点")?;
            match (*op, args.get(3)) {
                ("show" | "hide", None) => {
                    if *op == "show" && p.view().hidden.contains(&file_group(p.view(), e)) {
                        return Err("请先恢复隐藏的文件组".into());
                    }
                    p.view_mut().hidden_files.remove(&e.id);
                    p.view_mut()
                        .file_choices
                        .insert(e.id.clone(), *op == "show");
                }
                ("group", Some(name)) => {
                    file_name(name, &p)?;
                    p.view_mut()
                        .file_groups
                        .insert(e.id.clone(), name.to_string());
                }
                ("auto", None) => {
                    let v = p.view_mut();
                    v.hidden_files.remove(&e.id);
                    v.file_choices.remove(&e.id);
                    v.file_groups.remove(&e.id);
                }
                _ => return Err("未知文件操作".into()),
            }
        }
        ["import", next, base] => {
            let next = Catalog::from_file(Path::new(next))?;
            let old = Catalog::from_file(Path::new(base))?;
            if next.demo
                || next
                    .sources
                    .iter()
                    .any(|s| !matches!(s, Source::Desktop | Source::Downloads))
            {
                return Err("只接受桌面和下载的本机方案".into());
            }
            let diff = next.changed_groups(&old)?;
            let fresh = griddesk_preview::scan::roots(&next.sources)?;
            let files = file_list(p.downloads.unwrap_or(lib.downloads))?;
            count = diff.len();
            for row in diff {
                file_name(&row.group, &p)?;
                if !fresh.items.iter().any(|e| {
                    e.id == row.id
                        && row.size_bytes == e.size_bytes
                        && row.modified_unix == e.modified_unix
                        && e.kind == row.kind
                }) {
                    return Err("清单已过期，请重新盘点".into());
                }
                let live = files
                    .iter()
                    .find(|e| e.source == Some(row.source) && e.title == row.name)
                    .ok_or("请先启用对应目录，快捷方式请使用应用管理")?;
                p.view_mut()
                    .file_groups
                    .insert(live.id.clone(), row.group.clone());
            }
        }
        ["place", name, screen, col, row] => {
            let monitor = index(screen)?;
            if monitor > 1 || p.view().display.single && monitor > 0 {
                return Err("仅支持当前主屏或副屏".into());
            }
            let m = *map.list.get(monitor).ok_or("显示器不存在")?;
            let groups = lib.collect(&p)?;
            let n = groups
                .iter()
                .position(|g| g.name == *name)
                .ok_or("没有该卡片")?;
            let mut pos = layout::plan(&groups, &p, &lib, &style, &map)?[n].1;
            pos.monitor = monitor;
            pos.b.x = grid::start(m.w, grid::DX) + index(col)? as f32 * grid::DX;
            pos.b.y = grid::start(m.h, grid::DY) + index(row)? as f32 * grid::DY;
            if !layout::free(&map, pos, &[]) {
                return Err("超出工作区或与挂件冲突".into());
            }
            p.view_mut().pins.insert(map.key(name), pos.pin(&map));
            let actual = layout::plan(&groups, &p, &lib, &style, &map)?[n].1;
            if actual != pos {
                return Err("所选网格已被占用或布局不适配".into());
            }
        }
        ["cards"] => {}
        _ => return Err("请运行 griddesk-cli --help 查看 desktop 命令".into()),
    }
    if p.views
        .iter()
        .any(|v| v.file_groups.values().any(|n| p.custom.contains(n)))
    {
        return Err("文件分组不能与应用分组重名".into());
    }
    let groups = lib.collect(&p)?;
    let plan = layout::plan(&groups, &p, &lib, &style, &map)?;
    if args == ["cards"] {
        let cards=groups.iter().zip(plan).map(|(g,(_,pos))|{
            let m=map.list[pos.monitor];
            json!({"name":g.name,"screen":pos.monitor+1,"column":1+((pos.b.x-grid::start(m.w,grid::DX))/grid::DX).round() as usize,"row":1+((pos.b.y-grid::start(m.h,grid::DY))/grid::DY).round()as usize,"span":grid::label(pos.b)})
        }).collect::<Vec<_>>();
        return Ok(json!({"scene":p.view().name,"cards":cards}));
    }
    let mut result = json!({"applied":false,"scene":p.view().name,"cards":groups.len(),"operation":args[0],"changed":p!=initial||style!=crate::input::load(),"items":count});
    if args[0] == "portable" {
        result["roots"] = json!(lib.portable);
    }
    if apply {
        if Prefs::read()? != initial || crate::input::load() != original_style {
            return Err("配置已变化，请重新预览".into());
        }
        let guard = backup::before_change()?;
        backup::save(&p, &style)?;
        result["applied"] = json!(true);
        result["backup"] = json!(guard);
    }
    Ok(result)
}
