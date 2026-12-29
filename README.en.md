# GridDesk

A Windows 11 desktop organizer with movable cards, locally suggested app categories and separate layouts for daily work and games. The current interface is in Simplified Chinese.

[Windows x64 portable preview](https://github.com/Jaco528-git/GridDesk/releases/latest/download/GridDesk-win-x64.zip) · [Releases and checksums](https://github.com/Jaco528-git/GridDesk/releases/latest) · [中文](README.md)

![GridDesk controls rendered with synthetic filenames](docs/desktop.png)

## Try it

1. Exit other desktop organizers. Extract the entire ZIP to a permanent folder and run `GridDesk.exe`. The unsigned preview bundles .NET 10 and runs as your normal user.
2. Select a scene, review the app list and choose **预览布局** to preview. **应用到桌面** applies the cards and hides the native desktop icons.
3. Drag a header to snap a card to the grid. Click the scene name in the weather bar to switch between daily work (日常) and games (娱乐). Use the three-dot menu to change the card size or move the card to another display. Double-click the tray icon to return to settings.
4. To restore Windows, right-click the tray icon and select **退出并恢复 Windows 桌面**. If necessary run `GridDesk.exe --recover` and check Windows' Show desktop icons setting.

![Card menu, size options, display placement and scene picker](docs/menus.png)

## Behavior and limits

- **日常** and **娱乐** have separate selections and layouts. Search expands matching groups. New apps wait in **待归入** for review.
- The **框内分组** option groups apps inside a single draggable card when six or more apps are visible and at least two groups have two or more members each. Singletons stay unboxed. Each scene can also use separate cards or a flat grid.
- Click an app to launch it. Double-click files and folders to open them. Start a marquee in the gaps inside a card or Ctrl-click across cards. Press Esc to clear.
- **从当前场景隐藏** hides an entry. **移到回收站** acts on the original files and folders, including folder contents. Verify the confirmation list. Interrupted operations may complete only partially. No permanent-delete command is provided.
- One primary and one secondary screen at the same scale are supported. Third-party widget detection depends on window styles. Moving external widgets is opt-in.
- Settings and logs are in `%LOCALAPPDATA%\GridDesk`. Backups may contain personal paths. App discovery uses local desktop, Start Menu, registry and AppsFolder entries.
- Downloads integration, login startup and online weather are off by default. When enabled, Downloads reads only the top level. Loose EXE, MSI and MSIX files from the desktop and enabled Downloads folder appear together under **安装包**. Single-click to select, double-click to run. Review paths before recycling as some EXEs are portable apps. Weather sends city queries and coordinates to [Open-Meteo](https://open-meteo.com/) under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).

Build on Windows with the .NET 10 SDK. The tests use synthetic entries and do not take over your desktop.

```powershell
dotnet run --project tests/GridDesk.Tests.csproj -c Release
dotnet publish GridDesk.csproj -c Release -r win-x64 --self-contained true -p:DebugType=None -o artifacts/GridDesk
```

[MIT license](LICENSE). Runtime notices are included in the preview ZIP.
