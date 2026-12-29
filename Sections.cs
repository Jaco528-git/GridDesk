using System.Text.RegularExpressions;
namespace GridDesk;

internal static class Sections
{
    // Rules use local names only. The stored per-item choice takes precedence.
    static readonly Dictionary<string, (string Label, string Pattern)[]> Rules = new()
    {
        ["AI 助手"] = [
      ("插件与配套工具","cockpit[ -]?tools|cc[ -]?switch|切换器|用量|看板|汉化|插件"),
   ("本地模型","lm ?studio|ollama|llama\\.cpp|jan ai|gpt4all|comfy"),
   ("AI 编程","codex|cursor|qoder|kimi code|claude code|trae|antigravity|windsurf|github copilot"),
   ("Agent 平台","work ?buddy|z ?code|harness|openclaw|manus|agent"),
   ("对话助手","chatgpt|claude|豆包|doubao|千问|qianwen|yuanbao|通义|kimi|deepseek|gemini|元宝|copilot|cherry studio")],
        ["社交通讯"] = [
      ("工作与会议","腾讯会议|wemeet|voov|teams|飞书|企业微信|钉钉|zoom|slack|webex|lark"),
   ("游戏语音","黑盒语音|heyboxchat|kook|oopz|^cook$|^oops$|discord|yy语音|teamspeak"),
   ("日常聊天","微信|wechat|weixin|^qq(nt)?$|telegram|signal|whatsapp")],
        ["影音娱乐"] = [
      ("创作与剪辑","剪映|photoshop|davinci|obs studio|直播姬|premiere|audition|broadcast|capcut|lightroom"),
   ("音乐与音频","karaoke|edgetts|网易云|qq ?音乐|qqmusic|spotify|k ?歌|酷狗|酷我|录音|听歌|music|音频|喜马拉雅|foobar"),
   ("视频","抖音|哔哩哔哩|bilibili|youtube|potplayer|vlc|视频|播放器|media player|wmplayer|爱奇艺|优酷|player"),
   ("图片与壁纸","照片|图片|相机|wallpaper|看图")],
        ["系统工具"] = [
      ("硬件与驱动","nvidia|afterburner|rivatuner|amd|intel|realtek|fancontrol|3dmark|硬件|驱动|图吧|声音|音效|inzone|vgn|xHaptics|atk hub|soundswitch"),
   ("网络与远程","clash|远程|向日葵|todesk|anydesk|sunshine|vpn|network|remote desktop|代理|远控|迅雷"),
   ("搜索与文件管理","everything|资源管理器|7-zip|winrar|bandizip|nanazip|文件|压缩|file explorer|disk|磁盘|存储"),
   ("终端与命令行","终端|terminal|powershell|command prompt|wsl|命令提示符"),
   ("系统管理与安全","管理|设置|安全|防火墙|火绒|控制面板|还原|备份|注册表|task|control panel|windows|system|administrative|manager|registry"),
   ("效率与辅助","microsoft store|照片|截图|记事本|计算器|时钟|输入法|画图|powertoys|notepad|snipping|放大镜|朗读|键盘|便笺")],
        ["日常办公"] = [("Office", @"\b(word|excel|powerpoint|wps|visio|outlook|onenote|office|access|publisher|winword|powerpnt|olk)\b|microsoft 365|wps办公|金山办公"), ("表格与演示", "excel|powerpoint|表格|演示|ppt"), ("文档与协作", "腾讯文档|notion|文档|协作|飞书|vivo办公套件"), ("课程与学习", "cctalk|小鹅通|学习通|慕课"), ("绘图与流程", "draw[.]io|diagrams[.]net|亿图"), ("网盘与同步", "网盘|云盘|onedrive|icloud|dropbox|坚果云"), ("日程与邮件", "日历|滴答|todo|to do|邮件|邮箱|outlook|便笺")],
        ["文献与写作"] = [("文献管理", "zotero|endnote|mendeley|知网"), ("阅读与批注", "pdf|acrobat|caj|foxit|阅读|翻译"), ("笔记与写作", "typora|obsidian|笔记|写作")],
        ["数据与编程"] = [("统计与分析", "stata|rstudio|spss|^r |matlab|jupyter"), ("开发环境", "code|visual studio|pycharm|python|anaconda|idle|node"), ("版本与容器", "git|docker"), ("数据库", "sql|dbeaver|navicat|datagrip|odbc")],
        ["地理与制图"] = [("地理信息系统", "arcgis|arcmap|arccatalog|qgis|supermap|mapinfo"), ("遥感与分析", "envi|geoda|earth|saga")],
        ["游戏插件"] = [("模组管理", "mod|vortex|wemod|reshade"), ("网络加速", "加速|steam\\+\\+|watt toolkit"), ("控制与显示", "controller|borderless|overlay|dlss|手柄")],
        ["浏览器"] = [("网页浏览", "chrome|edge|firefox|brave|opera|vivaldi|浏览器")],
        ["游戏平台"] = [("综合平台", "steam|epic|wegame|gog|xbox"), ("厂商启动器", "战网|ubisoft|ea |riot|米哈游|launcher|rockstar")],
        ["辅助组件"] = [("开发附属工具", "developer|tools|python|sdk|debug|visual studio"), ("文档与示例", "readme|sample|docs|documentation|示例|文档")]
    };
    internal static bool CanSplit(string group) => Rules.TryGetValue(group, out var list) && list.Length > 1;
    internal static string Parent(string card)
    {
        int i = card.IndexOf(" · ", StringComparison.Ordinal);
        if (i <= 0)
            return card;
        var key = card[..i];
        return CanSplit(key) && Choices(key).Contains(card[(i + 3)..]) ? key : card;
    }
    internal static string Caption(string card)
    {
        string parent = Parent(card);
        if (parent == card)
            return card;
        string sub = card[(parent.Length + 3)..];
        return sub switch
        {
            "其他" => "其他" + parent.Replace(" 助手", "").Replace("日常", "").Replace("社交通讯", "通讯").Replace("影音娱乐", "影音").Replace("系统工具", "工具"),
            "插件与配套工具" => "AI 插件",
            "对话助手" => "AI 对话",
            _ => sub
        };
    }
    internal static string[] Choices(string group) => Rules.TryGetValue(group, out var rules) ? rules.Select(r => r.Label).Append("其他").ToArray() : [];
    internal static string Sub(Config c, Entry e)
    {
        var group = c.Category(e);
        if (e.IsFile)
        {
            if (group != "文档")
                return "";
            return e.Ext switch
            {
                ".md" or ".markdown" or ".mdx" => "Markdown",
                ".html" or ".htm" or ".mhtml" => "网页文档",
                ".pdf" => "PDF",
                ".doc" or ".docx" or ".docm" or ".wps" or ".rtf" => "Word 与文字",
                ".ppt" or ".pptx" or ".pptm" or ".pps" or ".ppsx" or ".dps" => "演示文稿",
                ".xls" or ".xlsx" or ".xlsm" or ".csv" or ".et" => "表格",
                _ => "其他文档"
            };
        }
        if (!Rules.TryGetValue(group, out var rules))
            return "";
        if (c.Subgroups.TryGetValue(e.Id, out var sub) && (sub == "其他" || rules.Any(x => x.Label == sub)))
            return sub;
        foreach (var r in rules)
        if (Regex.IsMatch(e.Name, r.Pattern, RegexOptions.IgnoreCase | RegexOptions.CultureInvariant, TimeSpan.FromMilliseconds(100)))
            return r.Label;
        return "其他";
    }
    internal static string SearchText(Config c, Entry e)
    {
        var alias = e.Name.ToLowerInvariant() switch
        {
            "kook" => "cook",
            "oopz" => "oops",
            "腾讯会议" => "wemeet meeting voov",
            "微信" => "wechat",
            "哔哩哔哩" => "bilibili b站",
            _ => ""
        };
        return $"{e.Name} {c.Category(e)} {Sub(c, e)} {alias}";
    }
}
