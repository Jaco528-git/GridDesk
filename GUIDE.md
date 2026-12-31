# <img src="images/icon.png" width="42" alt=""> GridDesk 2.0 Beta 2 · 使用与构建指南

Windows x64 · 2.0.0-beta.2。解压后双击蓝绿叠卡图标的 **GridDesk.exe**。不需要管理员权限，无需安装 .NET。当前构建未签名。

## 开始使用

1. 如果正在用 GridDesk 1.x、PecoFence 或其他桌面整理工具，请先从对应软件正常退出。不要让两个工具同时接管桌面。
2. 运行 `GridDesk.exe` 直接进入应用管理。左侧可搜索设置、切换便携扫描、文件整理与浏览、场景与天气、卡片外观、启动与系统。选好应用后点击「应用到桌面」。外观页的八个应用是示例，实际桌面使用本机的勾选和目录。
3. 右上角是天气栏。点场景名切换场景，点齿轮管理应用、外观和文件。关闭设置窗口不会停止已启用的桌面。
4. 退出时点齿轮里的「退出并还原桌面」，或右击托盘图标，选择「退出并还原桌面」。也可用同一目录的 `GridDesk.exe --restore`。软件按启用前的状态恢复 Windows 桌面图标，不会自动启动其他版本。

在「启动与系统」开启「开机自启」后，Windows 登录时会在后台恢复所选场景，默认使用上次保存的场景，不弹出设置窗口。开关立即写入当前用户的 Run 登记，关闭时只移除本程序的登记。请先将程序解压到固定目录。如果在 Windows 启动应用中另行禁用了 GridDesk，需要在那里重新启用。还原 Windows 桌面只停止本次显示。

## 按分类勾选应用

点分类名或左边的箭头展开和收起。右侧显示已选数和总数，横线表示部分已选。点右侧方框可以全选本组，再点一次取消全选。点应用名称或左侧方框只切换这一项，应用右侧菜单可调整分类。

在列表上方可以全部展开或收起。底部全选和取消作用于整个筛选范围，包含收起的分类。输入关键词会自动展开匹配项，整组勾选仅影响匹配的项目，清空搜索恢复原来的折叠状态。滚轮、滚动条和 Page Up / Page Down 都能浏览列表。点「应用到桌面」后，应用勾选和默认列表的展开状态按场景保存。

### 小分组与新应用

应用行右边的蓝色按钮可以选择小组，也可输入名称后点「新建并移入」。同一大类内可拖住应用名称、图标或左侧六个小点，放到小组标题或目标组的应用行。折叠的小组也能接收应用。拖到大类标题即可移出小组，Esc 取消。桌面上右击应用可以直接进入小组编辑。小组和勾选按场景保存，大类调整会影响所有场景。

用「＋ 新建小组」创建空组，再拖入成员。空组只出现在管理页。少于两项的小组不会在桌面生成单独的框。待归入按名称建议分类，未确认的新增应用不会自动显示。「智能勾选」只对当前待归入列表中已有明确建议的项目生效。手动添加支持本地程序和快捷方式。

![小组编辑示例](images/subgroups.png)

## 便携扫描

1. 从左侧「便携扫描」点「添加目录」，选择本机游戏库或免安装程序文件夹。也可以直接运行 `GridDesk.exe --portable`。默认没有扫描目录，添加后由所有场景共用，左右箭头切换目录。
2. 确认启动路径和识别依据。优先核对游戏启动说明和 README 中明确提到的本地 EXE，再参考发布程序、名称和目录结构。跳过常见更新、卸载和辅助程序。遇到多解、说明不符或入口遗漏，可以点「手动选程序」。选择文件后会在应用管理里预先勾选，仍需应用。请先确认程序来源可信。
3. 已有快捷方式尽量按目标路径去重并沿用原名。点大类按钮调整分类，点「查看分组」进入应用管理调整小组。选好当前场景的展示项后点「应用到桌面」。扫描不会执行说明里的命令或创建 Windows 快捷方式。
4. 保存的目录会随应用库定期刷新，新程序默认待归入。可点「重新扫描」立即更新。移除目录并应用后，仅靠该目录识别的入口会从各场景消失，已有独立快捷方式和文件保留。恢复含已移除路径的备份前，须先重新添加并应用这些目录。

只选具体目录，最多 32 个，不可互相包含。每个目录向下最多 6 层、12,000 个项目、512 个候选程序和 32 份小型文本说明（每份最多 96 KiB）。跳过网络路径、重解析点和常见资源目录。大型游戏库可按子目录分别添加。说明仅用于匹配目录内实际存在的程序，不传递启动参数。清单和设置备份都可能含私人路径。

```powershell
.\griddesk-cli.exe desktop portable scan "D:\Games"
.\griddesk-cli.exe desktop portable add "D:\Games"
.\griddesk-cli.exe desktop portable add "D:\Games" --apply
.\griddesk-cli.exe desktop portable
.\griddesk-cli.exe desktop portable remove "D:\Games"
```

`scan` 只预览一个目录，`add` 和 `remove` 仅在追加 `--apply` 后保存。添加目录不会自动勾选新程序。

## 文件、布局与备份

- 「文件整理」可分别为当前场景的桌面与下载目录选类型。选「仅指定项目」后只保留单独勾选的文件。单独选择优先于类型，点「恢复规则」取消例外。使用「只看未展示」找回隐藏的项目。点文件右侧的分组按钮可修改虚拟分组，不移动原件。「下载目录」总开关影响全部场景。「场景与天气」中的自动文件总开关会重置该场景的两套类型规则。
- 「布局与挂件」可选双屏或仅主屏，卡片独立设置排版、图标和宽度。默认排列只调整未手动摆放的卡片。窄卡和宽卡主要影响平铺，空间不足时以屏幕可用区域为准。预览以示意框展示当前屏幕与卡片位置。可以独立隐藏天气栏，之后从托盘打开设置。
- 「启动与系统」可指定登录场景、暂停或恢复卡片、导出选项与外观。导入只接受可信的本机备份，预览后应用将替换保存的设置并关闭联网天气。备份不含原文件或安装程序，手动添加的路径需已在本机确认。自启登记不随备份迁移。
- 导出设置可能包含本地路径，请勿公开。保存在不同窗口的草稿可能冲突。为避免覆盖，同时只编辑一份设置。

## 场景、天气和字号

- 「日常」和「娱乐」是初始场景。点右上角场景名，再选「管理场景与天气」，支持新建空白场景、复制、改名和移除。最多 50 个，至少保留一个。每个场景单独记住应用勾选、布局、文件显示规则和隐藏项。分类名称和天气由各场景共用。移除场景只移除对应的布局和显示设置。
- 可在场景列表选中场景，点「返回应用管理」继续选应用，最后点「应用到桌面」保存。新场景从空白开始，复制场景会沿用原布局，之后可以独立修改。也可运行 `GridDesk.exe --scenes` 直接打开此页。
- 全新安装默认显示日期。需要天气时，点天气栏左侧，打开「联网天气」并输入城市。程序会向 [Open-Meteo 地名查询](https://open-meteo.com/en/docs/geocoding-api)发送所填城市名，再按返回的城市坐标获取[当前天气](https://open-meteo.com/en/docs)。不会使用设备定位或上传桌面信息。每小时自动更新，失败后约十分钟重试。缓存过期时会标明，超过六小时后不再显示旧温度。可通过齿轮刷新。天气数据由 [Open-Meteo](https://open-meteo.com/) 提供。
- 点齿轮里的「卡片外观」调整颜色、不透明度、圆角和图标。大分类与小分类标题分别支持 11 到 18 的字号，居中加粗。点「更新桌面」保存。旧版外观设置自动兼容，新增加的小标题字号默认为 14。
- 在应用管理中可以筛选 Steam 游戏。程序检查本机各 Steam 库的安装清单和类型缓存，用应用 ID 合并重复入口，保留原勾选。游戏与应用分开，运行组件不作为游戏展示。若无法识别类型，则进入待分类。新游戏默认待确认，点击游戏时才通过 Steam 启动。无需登录、联网查询 Steam 或提供 API Key。只统计本机安装的内容。

![场景与天气示例](images/scenes.png)

## 桌面怎么操作

- 拖动标题时，卡片按格子移动。蓝框显示实际落点和行列占用，松手固定到预览位置，Esc 取消。点击三点菜单可以锁定、解锁、设置卡片高度或移动到另一块屏幕。只有空位可接收卡片，显示范围不足时会回到原位。
- 识别工作区、屏幕相对位置与缩放，分别保存每个场景的布局。外接屏切换输入后，只要 Windows 报告显示器增减或工作区变化，GridDesk 就会重新排版。仅切换显示器信号源但 Windows 仍报告双屏时，软件无法获知硬件输入源。
- 双屏优先将文件放到副屏。空间不足时依次调整卡片高度、列数、图标和行间距。至少 6 个应用且有两个子类各不少于 2 项时，可以显示框内分组。小屏空间紧张时会临时平铺，数量过多的分组保留滚动。
- 按住应用图标拖到同一卡片内的另一图标上可以排序。拖到另一个小组可换组，拖到组外空白处可移出。按住小组标题拖到另一个小组上调整顺序。靠近上下边缘可滚动。松手保存到当前场景，Esc 或拖出卡片取消。应用数量变化后仍按上面的规则决定是否显示小组。
- 应用单击启动。点击齿轮里的「待归入」或左击托盘图标管理勾选。支持名称或分类搜索、批量勾选、智能勾选和手动改分类。已有记录以本机选择为准。新增快捷方式进入待选范围，不自动启动程序。
- 桌面和下载的文件按类型合看，蓝点代表桌面，红点代表下载。悬停查看名称与来源。单击选中，双击打开。Ctrl 加单击可以多选，从文件卡片内拖出选框可以跨卡片选择。滚轮滚动，F5 刷新。
- 右击文件或文件夹，显示 Windows 经典文件菜单。打开方式、属性与扩展菜单取决于系统和文件类型。多选跨目录时，如果系统无法合成菜单，保留整批隐藏和回收功能。对单个项目选择「重命名」时由资源管理器进入改名。右键「在当前场景隐藏」只改显示。按 Delete 或使用系统菜单的标准「删除」命令时，直接移到 Windows 回收站，成功不弹窗。不能确认全部回收时，天气栏短暂提醒。误操作可从回收站还原。文件夹包含其中的内容。回收操作针对原件，会影响所有视图。系统不允许回收或文件发生变化时会拒绝继续，不提供永久删除。GridDesk 不回收应用和快捷方式。自行选用的第三方扩展命令由相应软件执行。
- 日常场景默认自动展示文件，娱乐场景默认只展示指定的内容。右击控制栏或托盘可以切换下载目录展示、当前场景文件规则和自动排版。隐藏只改变视图。

## 屏幕与数据

- 桌面卡片用 Rust、Win32 和 Direct2D 绘制，设置页使用 DirectWrite 和 DirectComposition。只创建卡片自己的窗口，不替换壁纸或拦截 Win+D。识别滴答清单和 Cockpit Tools 额度浮窗，默认沿用原位，按场景和屏幕组合记忆位置。松手靠近网格线时吸附，不强制缩放外部窗口。分别预留至少 6×2 和 3×2 个挂件格，实际窗口更大时按实际范围避让。若不希望程序管理挂件位置，可选「仅避让」。第三方软件更新后窗口识别可能失效。
- 启用时仅隐藏 Windows 原生图标。另一个同名进程负责在主程序意外退出时还原图标。显示器断开或 Explorer 重新启动后，若桌面未恢复，请运行 `GridDesk.exe --restore`。重新启用可用 `GridDesk.exe --desktop`。
- 试用包默认不登记自启，不自动清理旧版本。场景、勾选和位置保存在 `%USERPROFILE%\AppData\Local\GridDesk2`。外观样式保存在 `%LOCALAPPDATA%\GridDeskPreview2\appearance-v1.txt`。请勿分享个人配置。2.0 使用独立配置。请保留 1.x 安装目录和设置，切换版本时先退出当前版本。
- 点左侧「文件浏览」可查看只读文件列表，按桌面、下载、类型切换。点「图片库」才单独查看图片目录。媒体库里的空子目录只在列表中略过。桌面和下载中的空文件夹正常展示。图片、音乐、视频库均不会默认合并进桌面。
- 桌面与下载只扫描顶层项目。应用来自桌面、开始菜单、Windows 应用目录、本机注册信息、手动添加、便携扫描和本地 Steam 清单。仅有注册记录的项目仍可能遗漏或重名。程序读取 Steam 快捷方式的启动 ID、本机游戏类型、名称和游戏图标，不读取好友、登录凭证和存档。跳过隐藏、系统、离线、重解析点和常见未完成下载。可执行文件集中在「安装包」，其中也可能有便携程序。列表中同名不代表内容相同。命令行工具不会启动、回收或搬动文件。

![示例文件分组，使用虚构名称](images/files.png)

## 管理实际桌面的命令

将两个程序放在同一个目录。运行 `griddesk-cli desktop status` 查看汇总，`desktop apps`、`desktop files`、`desktop cards` 分别查看应用、文件和位置。前两项会包含名称，请勿公开输出。管理 ID 仅供本机操作，区别于旧文件方案的 ID。

```powershell
.\griddesk-cli.exe desktop status
.\griddesk-cli.exe desktop cards
.\griddesk-cli.exe desktop app 应用ID subgroup "Agent 平台"
.\griddesk-cli.exe desktop group "日常办公" "项目协作"
.\griddesk-cli.exe desktop switch "娱乐"
.\griddesk-cli.exe desktop place "日常办公" 1 1 2
.\griddesk-cli.exe desktop import next.json review.json
.\griddesk-cli.exe desktop backup settings.json
.\griddesk-cli.exe desktop restore settings.json
```

除单独的 backup 会创建新备份外，变更命令默认只预览。确认目标和场景后，在原命令末尾加 `--apply` 保存。每次写入会先在本机 GridDesk2 的 backups 目录自动备份，运行中的桌面自动读取更新。程序未运行时只保存设置。place 的屏幕、列、行从 1 开始。import 按新方案、原方案的顺序传入，只接受本机桌面与下载元数据一致的分组变更。操作不运行应用、不移动或删除原文件。

## 让 AI 协助整理

程序文件是 GridDesk.exe。griddesk-cli.exe 从终端调用，直接双击会很快退出。在本目录打开 PowerShell。先看调用说明和不带文件名的统计。

```powershell
.\griddesk-cli.exe skill
.\griddesk-cli.exe summary
.\griddesk-cli.exe summary --source downloads
```

可直接对本机有命令行权限的 AI 说这段话。

> 先运行当前目录的 griddesk-cli.exe skill，再运行 summary。只查我指定的来源。帮我把下载里的文档按用途分成少数几组，不确定的留给我确认。用 plan 和 regroup 创建两份不同的方案，用 check --against 核对，再用 GridDesk.exe --plan 打开新方案。不要移动或删除原件，不要把清单上传到外部服务。

下面的流程全程用虚构数据，示范两份同名 PDF 中只改一份的分组。输出路径已存在会报错。重试时请换新文件名。

```powershell
.\griddesk-cli.exe plan --demo --out before.json
$rows = .\griddesk-cli.exe list --from before.json --source desktop --query .pdf | ConvertFrom-Json
.\griddesk-cli.exe regroup --from before.json --id $rows.items[0].id --to 待提交 --out after.json
.\griddesk-cli.exe check --from after.json --against before.json
.\GridDesk.exe --plan after.json
```

不想生成方案文件时可直接查看示例，或使用随包提供的两份示例方案。

```powershell
.\GridDesk.exe --demo
.\GridDesk.exe --plan examples\after.json
.\griddesk-cli.exe check --from examples\after.json --against examples\before.json
```

## 命令和数据

| 命令 | 作用 |
|---|---|
| `skill` 和 `--help` | AI 使用说明和完整参数 |
| `summary` | 只输出数量、来源、类型、组数、同名组数与略过统计 |
| `list` | 输出带名称和 ID 的清单。默认每页 50 项，可用 `--limit` 和 `--offset`，按 `next_offset` 续查 |
| `plan` | 根据来源和类型生成分组。默认打印方案，加 `--out 新文件.json` 只创建一个新文件 |
| `regroup` | 从 `--from` 载入方案，把一个或多个 `--id` 指定的项目归入 `--to` 指定的组。任一 ID 无效即拒绝整批 |
| `check` | 检查 JSON 结构和 ID。加 `--against 原方案.json` 还会拒绝漏项、增项、来源或元数据变化，报告改组数量。不会对照磁盘重新扫描 |
| `GridDesk.exe --plan 文件.json` | 查看已保存的分组快照。即使本机文件发生变化，窗口也只显示这份方案中的内容 |

`summary`、`list` 和 `plan` 支持下列筛选。可以加 `--demo` 使用内置数据，或加 `--from 文件.json` 筛选已有方案。

- `--source` 可选 `desktop`、`downloads`、`pictures`、`screenshots`、`music`、`videos`，一次指定一个。默认是前两者合看。媒体库按需单独读取。
- `--kind` 可选 `document`、`folder`、`image`、`package`、`archive`、`audio`、`video`、`shortcut`、`other`。
- `--query 关键词` 匹配文件名。`--recent-days 7` 按盘点时刻之前 7 天的修改时间筛选，无法判断最后一次使用时间。
- `--out` 直接生成 UTF-8 JSON 文件，大小上限为 16 MiB。未指定时用标准输出。出错时标准错误流返回 JSON，退出码为 2。方案格式为 `griddesk.virtual.v1`。
- 文件名和方案可能涉及隐私。只向受信任的本地工具提供所需的最小范围。外部 AI 能看到什么取决于调用方。请勿将个人清单、预览截图或自定义分组纳入公开仓库。

## 从源码构建

使用 Windows x64、Rust 2024 edition 的 MSVC 工具链，以及带 Windows SDK 的 Visual Studio C++ 生成工具。用 x64 开发者 PowerShell 进入源码目录。默认通过 Cargo.lock 锁定依赖。

```powershell
cargo fmt --all --check
cargo test --release --locked
cargo clippy --all-targets --release --locked -- -D warnings
$env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS = "-Ctarget-feature=+crt-static --remap-path-prefix=$HOME=build"
cargo build --release --locked --target x86_64-pc-windows-msvc
.\target\x86_64-pc-windows-msvc\release\GridDesk.exe --smoke | Out-String
```

`--smoke` 在不可见的测试窗口验证绘制和交互。只有显式追加 `--local` 才在测试中读取真实顶层元数据。`--layout` 输出示例卡片坐标。`--render 新文件.png media --card` 导出示例卡片，`--render 新文件.png --demo` 导出虚构清单。更多选项见 `--help`。

## 程序图标

主图位于 `brand/GridDesk.svg`，程序资源 `GridDesk.ico` 包含 16 到 256 像素的 21 个尺寸。Windows 资源管理器和窗口使用同一组图标。移动到缩放比例不同的显示器时，程序重新加载大小两个图标。构建时直接使用 ICO。仅重新设计图标时需要 Node.js 和 sharp 0.35.5，在源码目录运行 `node brand/build-icon.cjs icon-output` 可生成一份新的 ICO 和透明 PNG。输出目录不能已存在。

## 测试与诊断

`GridDesk.exe --desktop-test` 通过隐藏窗口验证本机各场景、网格拖动、取消、滚动和命中区域，不改变原生图标。`--desktop-inspect` 检查实际显示的卡片数量、窗口层级、重叠、越界和网格对齐。`--layout-proof 新图片.png 0` 由程序重绘主屏卡片，将文件名替换为示例，仍包含本机应用名称和图标，仅供本地排查。副屏序号从 1 开始。

`GridDesk.exe --menu-test` 在解压目录下用附带样例检查托盘回调和 Windows 菜单，不执行菜单命令。`--steam-status` 显示本机安装数量及各场景的游戏展示总数。`--render 示例.png --scenes` 使用虚构设置导出场景管理示例。

项目代码采用 MIT 许可证。依赖声明见 `THIRD-PARTY-NOTICES.txt`。示例应用名和图标仅供识别，相关商标归各自所有者。
