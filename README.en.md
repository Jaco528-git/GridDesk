# GridDesk 2.0 Beta 2

Group Windows apps, desktop files and downloads into movable cards. Each scene remembers its own selections and layout. Grouping keeps files in their original folders.

**[Download Beta 2 for Windows x64](https://github.com/Jaco528-git/GridDesk/releases/download/v2.0.0-beta.2/GridDesk-2.0.0-beta.2-win-x64.zip)** · [Release notes](https://github.com/Jaco528-git/GridDesk/releases/tag/v2.0.0-beta.2) · [SHA-256](https://github.com/Jaco528-git/GridDesk/releases/download/v2.0.0-beta.2/SHA256SUMS.txt) · [简体中文](README.md)

Beta 2 adds opt-in discovery for portable apps and games. GridDesk uses Rust and native Windows graphics. The UI is in Simplified Chinese. The portable build targets Windows 11 x64, is unsigned and does not require .NET. The [1.16.0 stable release](https://github.com/Jaco528-git/GridDesk/releases/tag/v1.16.0) is still available.

![An example card with separate video and music groups](images/appearance.png)

## Get started

1. Disable autostart in the previous version and exit any other desktop organizers. Keep your 1.x folder and settings. Version 2.0 uses separate storage and does not migrate your 1.x configuration automatically.
2. Extract the entire archive into a permanent folder. Run **GridDesk.exe**. In **应用管理** (Apps), expand a category and choose the apps to show. In **文件整理** (Files), select file types separately for Desktop and Downloads.
3. Choose **预览布局** (Preview) and **应用到桌面** (Apply). Drag card headers to snap them to the grid or move them between displays. Closing settings leaves the cards running.
4. Right-click the tray icon and choose **退出并还原桌面** to exit and restore desktop icons. If needed, run `.\GridDesk.exe --restore` from the extracted folder. To go back to 1.x, turn off 2.0 autostart, restore the desktop, then open 1.x.

## Organize your desktop

- **Apps and subgroups.** Drag an app to a subgroup header, even when collapsed. Use the blue menu beside an app to choose or create a subgroup. Review newly discovered apps before displaying them. Steam detection uses locally installed games.
- **Files.** Click to select, double-click to open, and use Ctrl or drag a selection box for multiple items. **Delete sends the original items to the Windows Recycle Bin without a confirmation dialog.** To remove items from a scene without deleting them, uncheck them or use **在当前场景隐藏** (Hide in current scene).
- **Scenes.** Create separate layouts for work or games. Use **布局与挂件** (Layout and widgets) to choose one or two displays and adjust card widths and icons. Detection of third-party widgets depends on their window implementation.
- **Startup.** Use **启动与系统** (Startup and system) for background startup, pause, settings export and restore preview. Backups may include private paths. Keep them local.
- **Weather.** Online weather is optional. When enabled, GridDesk sends the city you enter and the resulting coordinates to [Open-Meteo](https://open-meteo.com/).

![Collapsible application groups](images/home.png)

## Portable apps and games

Open **便携扫描** and choose a local folder. Review the proposed EXE, its source and category. Select **加入场景** and then **应用到桌面** to show an app. Existing shortcut targets are reused. A manual picker is available for ambiguous launchers. Scanning never runs instructions or moves files. Use `griddesk-cli desktop portable scan "D:\Games"` to preview one folder locally. The JSON includes full paths.

![Portable app discovery and launch paths, using sample data](images/portable.png)

Saved folders are checked periodically. New entries wait for your review. Removing a folder hides apps found only through that folder in every scene and leaves original files and shortcuts intact.

**Upgrading from Beta 1** — Export settings under **启动与系统**, close settings, then exit from the tray using **退出并还原桌面**. Back up the old program and extract the entire Beta 2 archive into the same folder. Your saved scenes and layouts carry over. Scan folders start empty.

## CLI and source

Keep the two executables together. Run these commands in PowerShell to see the usage guide, inventory totals and current scene status.

```powershell
.\griddesk-cli.exe skill
.\griddesk-cli.exe summary
.\griddesk-cli.exe desktop status
```

Commands that change the desktop configuration preview changes by default. Add `--apply` to save after review. GridDesk backs up settings before applying CLI changes. Do not share private inventories, paths or backup files in public issues.

To build, use a Windows x64 developer shell with the Rust MSVC toolchain, Visual Studio C++ Build Tools and the Windows SDK.

```powershell
cargo test --release --locked
cargo build --release --locked --target x86_64-pc-windows-msvc
```

[Full guide in Chinese](GUIDE.md) · [Report an issue](https://github.com/Jaco528-git/GridDesk/issues) · [MIT license](LICENSE) · [Third-party notices](THIRD-PARTY-NOTICES.txt)
