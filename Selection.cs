using System.Text.RegularExpressions;

namespace GridDesk;

// Only high confidence identities have an automatic destination.
// A category chosen by the owner always wins over these local rules.
internal static class Selection
{
    internal const string Pending = "待分类", Helper = "辅助组件";
    static readonly RegexOptions Flags = RegexOptions.IgnoreCase | RegexOptions.CultureInvariant;
    static Regex Rx(string s) => new(s, Flags | RegexOptions.Compiled, TimeSpan.FromMilliseconds(200));
    static readonly Regex Auxiliary = Rx(@"(^|\b)(?:tools for desktop apps|tools for uwp apps|blackmagic raw speed test|blackmagic proxy generator lite|davinci control panels|fairlight studio utility|app recovery|helper|server host|documentation|module docs|app cert kit|developer powershell|developer command prompt|debuggable package manager|skin format|localization reference|samples?|windows software development kit|application verifier|install manager|native tools command prompt|cross tools command prompt|install additional tools|error reporter|bug report tool|support center|git faqs|python install manager|desktop overlay host|office 语言首选项|office 遥测日志|pythonw|pywmanager|pymanager|pyw|iediagcmd|sdxhelper|msoadfsb|msoasb|msoxmled|skypeserver|wabmig|tabtip|make\.hlp|xboxpcappadminserver|xboxpcappce|windowspackagemanagerserver)\b|extensionhelper$|browsernativemessagehost|childsession.service|^icloud(?:chrome|firefox)$|(?:语言首选项|遥测日志|使用问题反馈)$");
    static readonly Regex GameLink = Rx(@"^(?:steam://(?:run|rungameid)/[0-9]+(?:/|$)|com\.epicgames\.launcher://apps/)|\\steamapps\\common\\");
    static readonly Regex NeedsChoice = Rx(@"^(?:小黑盒|哈基麦|skydive|apollo|veyra|launcher|配置工具|隔空传送|AI 录音笔|夸克|quark|地图|obsidian|幕布|语雀|comfy desktop|antigravity 看板与汉化更新|cursor|uwphook|gamehubmanager)$");
    static readonly (Regex re, string category)[] Known = new (string pattern, string category)[]{
  (@"^(?:steam|epic games launcher|epic games|wegame|战网|暴雪战网|battle\.net|ubisoft connect|ea app|ea|gog galaxy|origin|xbox|steam 平台|蒸汽平台|米哈游启动器|hoyoplay|riot client|网易游戏平台|rockstar games launcher|paradox launcher(?: v\d+)?|uplay)$","游戏平台"),
  (@"^(?:borderless gaming|controller companion|vortex|mod ?manager|mayflymods|uemodmanager|hunterpie|MHGU-MHXX-HP-Overlay|dlss swapper|mod organizer(?: \d+)?|wemod|watt toolkit|steam\+\+|reshade|overwolf|狩技MOD盒子|小黑盒加速器|UU加速器|网易UU加速器)$|游戏加速器|游戏插件|游戏助手|游戏模组","游戏插件"),
  (@"^(?:原神|鸣潮|英雄联盟|绝地求生|星际争霸|魔兽世界|我的世界|minecraft|valorant|dota 2|艾尔登法环|燕云十六声|鬼武者 Way of the Sword|Sekiro|Deadlock|Ninja Gaiden 4|Street Fighter 6)(?:$|[ ：™])|崩坏[：: ]?星穹铁道","游戏"),
  (@"^(?:zotero|endnote|mendeley|知网|知云|cajviewer|adobe acrobat|acrobat|typora|sumatrapdf|foxit pdf)(?:$|\b|阅读|翻译)","文献与写作"),
  (@"^(?:arcgis|arcmap|arccatalog|qgis|geoda|google earth|envi|supermap|mapinfo|saga gis)(?:$|\b)|^地理信息","地理与制图"),
  (@"^(?:chatgpt|codex|claude|deepseek|千问|qianwen|通义|kimi|豆包|doubao|gemini|antigravity|workbuddy|zcode|copilot|ollama|cherry studio|lm studio|腾讯元宝|元宝|yuanbao|qoder|windsurf|manus|github copilot)(?:$|[ \-（(])","AI 助手"),
  (@"^(?:visual studio code|vs code|visual studio|python(?:3(?:\.\d+)?)?|pycharm|anaconda|rstudio|r x64|r i386|stata(?:se|mp|ic)?\d*|spss|ibm spss|mysql|postgresql|sql server|jupyter|git bash|git cmd|git gui|github desktop|matlab|positron|dbeaver|navicat|docker|datagrip|node\.js|idle|odbc data sources|py|wsl)(?:$|\b)","数据与编程"),
  (@"^(?:微信|weixin|wechat|qq|qqnt|telegram|discord|钉钉|飞书|腾讯会议|teams|microsoft teams|ms-teams|企业微信|kook|黑盒语音|oopz)$","社交通讯"),
  (@"^(?:microsoft edge|msedge|google chrome|chrome|firefox|mozilla firefox|vivaldi|brave|opera|iexplore|internet explorer)(?:$| beta$| dev$)|浏览器$","浏览器"),
  (@"^(?:youtube|哔哩哔哩|网易云音乐|qq音乐|potplayer|vlc|抖音|spotify|剪映|adobe photoshop|photoshop|obs studio|wallpaper engine|照片|媒体播放器|windows media player|wmplayer|相机|录音机|听歌识曲|K歌助手|davinci resolve|blackmagic raw player|nvidia broadcast)(?:$|\b|官方|直播|专业)","影音娱乐"),
  (@"^(?:腾讯文档|notion|word|excel|powerpoint|wps|outlook|onenote|microsoft (?:word|excel|powerpoint|office|outlook|visio|onenote|access|publisher|365)|winword|powerpnt|publisher|access|onedrive|百度网盘|夸克网盘|123云盘|坚果云|icloud|邮箱|日历|便笺|滴答清单|todo|to do|visio|draw\.io|vivo办公套件|spreadsheet compare|power automate|olk|有道翻译)(?:$|\b)","日常办公"),
  (@"^(?:msi afterburner|rivatuner(?: statistics server)?|nvidia app|迅雷|终端|terminal|windows terminal|windows powershell|powershell|wt|command prompt|control panel|run|administrative tools|magnify|narrator|on-screen keyboard|voiceaccess|livecaptions|task manager|file explorer|remote desktop connection|steps recorder|component services|computer management|dfrgui|disk cleanup|event viewer|iscsi initiator|memory diagnostics tool|performance monitor|print management|recoverydrive|registry editor|resource monitor|security configuration management|services|system configuration|system information|task scheduler|windows defender firewall|character map|wsl settings|snippingtool|winget|notepad|realtek audio console|mspaint|microsoft store|store|windows 备份|windows 安全中心|windows hdr 校准|game bar|画图|手机连接|快速助手|时钟|火绒安全软件|火绒日志|微信输入法|vivo远控pc|uu远程|设置|截图工具|记事本|计算器|7-zip|winrar|bandizip|nanazip|clash|flclash|everything|powertoys|sunshine|向日葵|todesk|fancontrol|anydesk|geek|nvidia control panel|amd software|3dmark|atk hub|soundswitch|inzone hub|vgn vhub|xHaptics Engine|Flydigi xHaptics Engine|图吧工具箱)(?:$|\b)","系统工具")
 }.Select(pair => (Rx(pair.pattern), pair.category)).ToArray();
    static readonly Regex RxExtraAI = Rx(@"^(cockpit[ -]?tools|cc[ -]?switch(?: desktop)?|lm ?studio|z ?code|work ?buddy|claude code|openclaw|trae)(?:$|\s|\()");
    static readonly Regex RxExtraSocial = Rx(@"^(腾讯会议|wemeetapp|voov meeting|(?:microsoft )?teams|ms-teams|黑盒语音|kook|oopz|heyboxchat|zoom|slack|yy语音|teamspeak)(?:$|[ -]|（)");
    static readonly Regex RxExtraMedia = Rx(@"^(抖音|哔哩哔哩|bilibili|youtube|qq ?音乐|qqmusic|网易云音乐|全民k歌|k歌|酷狗音乐|酷我音乐|优酷|爱奇艺|腾讯视频)(?:$|[ -]|客户端|电脑版|桌面版|极速版|直播)");
    internal static string Classify(string name, string target)
    {
        string label = name.Trim();
        if (Auxiliary.IsMatch(label))
            return Helper;
        if (RxExtraAI.IsMatch(label))
            return "AI 助手";
        if (RxExtraSocial.IsMatch(label))
            return "社交通讯";
        if (RxExtraMedia.IsMatch(label))
            return "影音娱乐";
        if (NeedsChoice.IsMatch(label))
            return Pending;
        foreach (var (re, cat) in Known)
        if (re.IsMatch(label))
            return cat;
        if (GameLink.IsMatch(target))
            return "游戏";
        // An HTML document, shortcut or browser app may use a shared host. Never classify it as its host.
        if (target.EndsWith(".exe", StringComparison.OrdinalIgnoreCase))
        {
            var exe = Path.GetFileNameWithoutExtension(target);
            if (!string.Equals(label, exe, StringComparison.OrdinalIgnoreCase) && !NeedsChoice.IsMatch(exe))
                foreach (var (re, cat) in Known)
                if (re.IsMatch(exe) && cat is "地理与制图" or "文献与写作" or "游戏平台" or "游戏插件")
                    return cat;
        }
        return Pending;
    }
    internal static bool Unclear(Config c, Entry e) => !e.IsFile && c.Category(e) == Pending;
    internal static bool Safe(Entry e) => !e.IsFile && e.Group is not (Pending or Helper or "其他应用");
    static readonly Regex Primary = Rx(@"^(?:WPS Office|Word|PowerPoint|Excel|腾讯文档|Microsoft Teams|QQ|微信|Notion|Zotero|RStudio|Stata\w*|ArcGIS Pro|QGIS Desktop.*|GitHub Desktop|Microsoft Edge|Google Chrome|VS Code|Visual Studio Code|百度网盘|夸克网盘|坚果云|滴答清单|PotPlayer.*|Steam|Epic Games Launcher|WeGame|Vortex|FlClash|Everything|Bandizip|截图工具|NanaZip|Terminal|终端|QQ音乐|网易云音乐|哔哩哔哩|飞书|腾讯会议|Qoder CN|ChatGPT|Claude|DeepSeek Harness|千问|ZCode|WorkBuddy|Codex|Cursor|豆包|Antigravity|Cherry Studio|LM Studio|Kimi Code|Copilot)$");
    internal static string? Reason(Config c, Entry e)
    {
        if (e.IsFile || !c.Reviewed.Contains(e.Id) || Unclear(c, e))
            return null;
        string group = c.Category(e);
        if (c.IsMuted(e) || group == Helper || e.Group == Helper)
            return null;
        if (c.Current is "纯净" or "汇报")
            return null;
        bool chosen = c.Categories.ContainsKey(e.Id);
        bool main = Primary.IsMatch(e.Name) || e.Recommended;
        if (c.Current == "日常")
        {
            if (chosen)
                return "你已指定分类";
            return main ? (e.Recommended ? "桌面已有或常用入口" : "常用主程序") : null;
        }
        if (!c.S.Defaults.Contains(group))
            return null;
        if (chosen)
            return "符合本场景的自定分类";
        if (main)
            return c.Current + "常用入口";
        if (c.Current == "娱乐" && group is "游戏" or "游戏插件" or "游戏平台")
            return "已识别的游戏相关入口";
        if (c.Current == "科研" && group is "地理与制图" or "文献与写作")
            return "科研专用工具";
        return null;
    }
    internal record Proposal(Entry Item, string Explanation, bool ManuallyOff);
    internal static List<Proposal> Suggestions(Config c, IEnumerable<Entry> source)
    {
        var ids = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        string Key(Entry e) => c.Category(e) + "|" + e.Name.Trim().ToUpperInvariant();
        var list = source.ToArray();
        foreach (var e in list.Where(c.S.Show))
            ids.Add(Key(e));
        List<Proposal> result = [];
        foreach (var e in list.OrderBy(x => c.S.Off.Contains(x.Id)).ThenByDescending(e => e.Recommended).ThenBy(e => e.Name))
        {
            var why = Reason(c, e);
            if (why == null || c.S.Show(e) || !ids.Add(Key(e)))
                continue;
            result.Add(new(e, why, c.S.Off.Contains(e.Id)));
        }
        return result;
    }
}
