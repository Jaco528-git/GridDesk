using System.Net.Http;
using System.Globalization;
namespace GridDesk;

static class Forecast
{
    static readonly HttpClient http = new() { Timeout = TimeSpan.FromSeconds(10) };
    static (string name, DateTime at, string text) cache = ("", DateTime.MinValue, "");
    public static string Local => DateTime.Now.ToString("M月d日 ddd", CultureInfo.GetCultureInfo("zh-CN"));
    public static async Task<string> Read(string city)
    {
        if (city.Length == 0 || city.Length > 60)
            return "请设置城市";
        if (cache.name == city && DateTime.Now - cache.at < TimeSpan.FromHours(1))
            return cache.text;
        try
        {
            using var geo = JsonDocument.Parse(await http.GetStringAsync("https://geocoding-api.open-meteo.com/v1/search?count=1&language=zh&name=" + Uri.EscapeDataString(city)));
            if (!geo.RootElement.TryGetProperty("results", out var list) || list.GetArrayLength() == 0)
                return "未找到城市";
            var first = list[0];
            var lat = first.GetProperty("latitude").GetRawText();
            var lon = first.GetProperty("longitude").GetRawText();
            using var data = JsonDocument.Parse(await http.GetStringAsync("https://api.open-meteo.com/v1/forecast?latitude=" + lat + "&longitude=" + lon + "&current=temperature_2m,weather_code"));
            var current = data.RootElement.GetProperty("current");
            var degree = current.GetProperty("temperature_2m").GetDouble();
            string sky = current.GetProperty("weather_code").GetInt32() switch
            {
                0 => "晴",
                1 or 2 => "多云",
                3 => "阴",
                45 or 48 => "雾",
                >= 95 => "雷雨",
                >= 71 and <= 77 or 85 or 86 => "雪",
                _ => "雨"
            };
            string txt = first.GetProperty("name").GetString() + "  " + degree.ToString("0") + "° " + sky;
            cache = (city, DateTime.Now, txt);
            return txt;
        }
        catch { return cache.name == city ? cache.text + " · " + cache.at.ToString("HH:mm") : "天气暂不可用"; }
    }
}
