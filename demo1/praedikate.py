def _rel(f, r):
    v = f(r, "release")
    return None if v is None else str(v)

def _major(f, r):
    t = _rel(f, r)
    if t is None:
        return None
    if "@" in t:
        t = t.split("@")[-1]
    t = t.strip()
    if t[:1] in ("v", "V"):
        t = t[1:]
    d = ""
    for ch in t:
        if ch.isdigit():
            d += ch
        else:
            break
    return int(d) if d else None

def _base(f, r):
    t = _rel(f, r)
    if t is None:
        return None
    if "@" in t:
        t = t.split("@")[-1]
    t = t.strip()
    if t[:1] in ("v", "V"):
        t = t[1:]
    return t.split("-")[0]

def _tage_seit(f, r):
    c = f(r, "commit")
    if c is None or f.jetzt is None:
        return None
    return tage(c, f.jetzt)

def _aktiv(f, r):
    d = _tage_seit(f, r)
    return d is not None and d <= 30

def _inaktiv(f, r):
    d = _tage_seit(f, r)
    return d is not None and d > 30

_LV = {
    "AGPL-3.0": {"AGPL-3.0", "AGPL-3.0-only", "AGPL-3.0-or-later"},
    "GPL-3.0": {"GPL-3.0", "GPL-3.0-only", "GPL-3.0-or-later"},
}

def _lic(f, r, x):
    v = f(r, "lizenz")
    return v is not None and v in _LV.get(x, {x})

def _lic_known_not(f, r, x):
    v = f(r, "lizenz")
    return v is not None and v not in _LV.get(x, {x})

_R = {"<1000": 0, "1000..5000": 1, "5000..20000": 2, ">=20000": 3}

def _rank(f, r):
    v = f(r, "sterne")
    return _R.get(v) if v is not None else None

def _higher(f, a, b):
    ra, rb = _rank(f, a), _rank(f, b)
    return ra is not None and rb is not None and ra > rb

def _stars(f, r, s):
    return f(r, "sterne") == s

def _not_arch(f, r):
    return f(r, "archiviert") is False

def _newer(f, a, b):
    ca, cb = f(a, "commit"), f(b, "commit")
    if ca is None or cb is None:
        return False
    return tage(cb, ca) > 0

def _rel_eq(f, r, x):
    return _rel(f, r) == x

def _major_eq(f, r, n):
    return _major(f, r) == n

def _same_lic(f, a, b, x):
    return _lic(f, a, x) and _lic(f, b, x)

ALL_REPOS = [
    "n8n-io/n8n", "google-gemini/gemini-cli", "koala73/worldmonitor", "D4Vinci/Scrapling", "ruvnet/ruflo",
    "upstash/context7", "sansan0/TrendRadar", "ChromeDevTools/chrome-devtools-mcp", "DeusData/codebase-memory-mcp",
    "reactive-resume/reactive-resume", "bytedance/UI-TARS-desktop", "DayuanJiang/next-ai-draw-io",
    "github/github-mcp-server", "mksglu/context-mode", "oraios/serena", "assafelovic/gpt-researcher",
    "activepieces/activepieces", "pascalorg/editor", "modelcontextprotocol/python-sdk", "czlonkowski/n8n-mcp",
    "1Panel-dev/MaxKB", "Evil0ctal/Douyin_TikTok_Download_API", "modelscope/FunASR", "nukeop/nuclear",
    "wanshuiyin/Auto-claude-code-research-in-sleep", "microsoft/mcp-for-beginners", "triggerdotdev/trigger.dev",
    "xpzouying/xiaohongshu-mcp", "budtmo/docker-android", "open-metadata/OpenMetadata", "yusufkaraaslan/Skill_Seekers",
    "xerj-org/xerj", "modelcontextprotocol/typescript-sdk", "ccfos/nightingale", "mrexodia/ida-pro-mcp",
    "JoeanAmier/XHS-Downloader", "OpenByteInc/QuantDinger", "0x4m4/hexstrike-ai", "apify/apify-mcp-server",
    "tadata-org/fastapi_mcp", "0xJacky/nginx-ui", "xinnan-tech/xiaozhi-esp32-server", "mcp-use/mcp-use",
    "trailhq/Trail-Code", "Agents365-ai/drawio-skill", "awslabs/mcp", "openstatusHQ/openstatus",
    "homarr-labs/dashboard-icons", "firerpa/lamda", "osaurus-ai/osaurus", "yzfly/Awesome-MCP-ZH",
    "firecrawl/firecrawl-mcp-server", "devlikeapro/waha", "AgentDeskAI/browser-tools-mcp", "Zipstack/unstract",
    "BrowserMCP/mcp", "Ryze-AI-Adgent/open-seo-mcp-skills", "getsentry/MobileBuildMCP", "MinishLab/semble",
    "lemonade-sdk/lemonade", "bethington/ghidra-mcp", "Klavis-AI/klavis", "irinabuht12-oss/google-ads-meta-ads-mcp",
    "54yyyu/zotero-mcp", "KnockOutEZ/wigolo", "irinabuht12-oss/marketing-skills", "JerBouma/FinanceToolkit",
    "FunnyWolf/Viper", "vitali87/code-graph-rag", "TabularisDB/tabularis", "exa-labs/exa-mcp-server",
    "atilaahmettaner/tradingview-mcp", "clidey/whodb", "u14app/deep-research", "modelcontextprotocol/csharp-sdk",
    "speedyapply/JobSpy", "IvanMurzak/Unity-MCP", "microsoft/flint-chart", "dagucloud/dagu", "open-webui/mcpo",
]

REPOS_A = [
    "n8n-io/n8n", "google-gemini/gemini-cli", "koala73/worldmonitor", "D4Vinci/Scrapling", "ruvnet/ruflo",
    "upstash/context7", "ChromeDevTools/chrome-devtools-mcp", "DeusData/codebase-memory-mcp",
    "reactive-resume/reactive-resume", "bytedance/UI-TARS-desktop", "DayuanJiang/next-ai-draw-io",
    "github/github-mcp-server", "mksglu/context-mode", "oraios/serena", "assafelovic/gpt-researcher",
    "activepieces/activepieces", "pascalorg/editor", "modelcontextprotocol/python-sdk", "sansan0/TrendRadar",
    "czlonkowski/n8n-mcp",
]

REPOS_B = [
    "0x4m4/hexstrike-ai", "tadata-org/fastapi_mcp", "BrowserMCP/mcp", "Klavis-AI/klavis",
    "irinabuht12-oss/google-ads-meta-ads-mcp", "speedyapply/JobSpy", "open-webui/mcpo", "FunnyWolf/Viper",
    "u14app/deep-research",
]

FIVE = ["n8n-io/n8n", "google-gemini/gemini-cli", "koala73/worldmonitor", "D4Vinci/Scrapling", "ruvnet/ruflo"]

AGPL5 = ["koala73/worldmonitor", "nukeop/nuclear", "0xJacky/nginx-ui", "openstatusHQ/openstatus", "Zipstack/unstract"]

NOASS8 = [
    "n8n-io/n8n", "mksglu/context-mode", "oraios/serena", "activepieces/activepieces", "budtmo/docker-android",
    "modelcontextprotocol/typescript-sdk", "KnockOutEZ/wigolo", "modelcontextprotocol/csharp-sdk",
]

SDKS = ["modelcontextprotocol/python-sdk", "modelcontextprotocol/typescript-sdk", "modelcontextprotocol/csharp-sdk"]

PRE1 = ["google-gemini/gemini-cli", "D4Vinci/Scrapling", "DeusData/codebase-memory-mcp", "bytedance/UI-TARS-desktop",
        "DayuanJiang/next-ai-draw-io"]

MIT9 = ["ruvnet/ruflo", "upstash/context7", "DeusData/codebase-memory-mcp", "reactive-resume/reactive-resume",
        "pascalorg/editor", "github/github-mcp-server", "modelcontextprotocol/python-sdk", "czlonkowski/n8n-mcp",
        "modelscope/FunASR"]

MCP3 = ["apify/apify-mcp-server", "firecrawl/firecrawl-mcp-server", "exa-labs/exa-mcp-server"]

def _f01(f):
    c = f("n8n-io/n8n", "commit")
    if c is None:
        return False
    d = tage(c, "2026-07-31")
    return 0 <= d <= 30

def _f30(f):
    t = _rel(f, "awslabs/mcp")
    return t == "2026.07.20260728181317" and t.startswith("2026.07")

def _f31(f):
    t = _rel(f, "devlikeapro/waha")
    if t != "2026.7.2":
        return False
    p = t.split(".")
    return len(p) >= 2 and p[0] == "2026" and p[1] == "7"

def _f38(f):
    t = _rel(f, "activepieces/activepieces")
    return t == "0.86.3-rc.10" and "-rc" in t.lower()

def _f39(f):
    t = _rel(f, "1Panel-dev/MaxKB")
    return t == "v2.10.4-lts" and t.endswith("-lts")

def _f40(f):
    t = _rel(f, "open-metadata/OpenMetadata")
    return t == "1.13.2-release" and t.endswith("-release")

def _f55(f):
    return _lic(f, "ruvnet/ruflo", "MIT") and all(_lic_known_not(f, r, "MIT") for r in FIVE if r != "ruvnet/ruflo")

def _f66(f):
    known = [r for r in REPOS_B if f(r, "lizenz") is not None and f(r, "lizenz") != "NOASSERTION"]
    mit = [r for r in known if _lic(f, r, "MIT")]
    return len(known) == 8 and len(mit) == 6 and 2 * len(mit) > len(known)

def _f67(f):
    a = sum(1 for r in REPOS_B if _stars(f, r, "5000..20000"))
    b = sum(1 for r in REPOS_B if _stars(f, r, "1000..5000"))
    return a == 6 and b == 3

def _f70(f):
    return f("ruvnet/ruflo", "commit") == "2026-07-30" and f("upstash/context7", "commit") == "2026-07-30"

def _f71(f):
    a, b = f("modelcontextprotocol/python-sdk", "commit"), f("n8n-io/n8n", "commit")
    return a is not None and b is not None and tage(a, b) == 1

def _f75(f):
    rs = ["sansan0/TrendRadar", "1Panel-dev/MaxKB", "JoeanAmier/XHS-Downloader", "dagucloud/dagu"]
    if not all(_lic(f, r, "GPL-3.0") for r in rs):
        return False
    s = set(f(r, "sterne") for r in rs)
    return {">=20000", "5000..20000", "1000..5000"} <= s

def _f80(f):
    return _higher(f, SDKS[0], SDKS[1]) and _higher(f, SDKS[1], SDKS[2])

def _f82(f):
    return _lic(f, SDKS[0], "MIT") and _lic_known_not(f, SDKS[1], "MIT") and _lic_known_not(f, SDKS[2], "MIT")

def _f88(f):
    t = _rel(f, "JoeanAmier/XHS-Downloader")
    return t == "2.7" and t[:1] not in ("v", "V") and len(t.split(".")) == 2

def _f89(f):
    rs = ["n8n-io/n8n", "upstash/context7", "nukeop/nuclear", "modelcontextprotocol/typescript-sdk"]
    return all(_rel(f, r) is not None and "@" in _rel(f, r) for r in rs)

def _f90(f):
    t = _rel(f, "Evil0ctal/Douyin_TikTok_Download_API")
    return t == "V4.1.2" and t.startswith("V") and _major(f, "Evil0ctal/Douyin_TikTok_Download_API") is not None

def _f91(f):
    return (_rel_eq(f, "IvanMurzak/Unity-MCP", "0.86.3") and _rel_eq(f, "activepieces/activepieces", "0.86.3-rc.10")
            and _base(f, "IvanMurzak/Unity-MCP") == "0.86.3" and _base(f, "activepieces/activepieces") == "0.86.3")

def _f96(f):
    d = _tage_seit(f, "tadata-org/fastapi_mcp")
    return (_rel_eq(f, "tadata-org/fastapi_mcp", "v0.4.0") and _major_eq(f, "tadata-org/fastapi_mcp", 0)
            and d is not None and d > 300)

def _f97(f):
    return (_rel_eq(f, "open-webui/mcpo", "v0.0.20") and _major_eq(f, "open-webui/mcpo", 0)
            and _inaktiv(f, "open-webui/mcpo"))

def _f107(f):
    a, b = "Ryze-AI-Adgent/open-seo-mcp-skills", "irinabuht12-oss/google-ads-meta-ads-mcp"
    sa, sb = f(a, "sterne"), f(b, "sterne")
    return _same_lic(f, a, b, "MIT") and sa is not None and sa == sb

def _f111(f):
    top = [r for r in ALL_REPOS if _stars(f, r, ">=20000")]
    mit = sum(1 for r in top if _lic(f, r, "MIT"))
    apa = sum(1 for r in top if _lic(f, r, "Apache-2.0"))
    return len(top) == 23 and mit == 9 and apa == 6 and mit > apa

def _f115(f):
    a, b = "nukeop/nuclear", "triggerdotdev/trigger.dev"
    sa, sb = f(a, "sterne"), f(b, "sterne")
    return sa is not None and sa == sb and _lic(f, a, "AGPL-3.0") and _lic(f, b, "Apache-2.0")

PRAEDIKATE = {
    "F01": _f01,
    "F02": lambda f: _aktiv(f, "google-gemini/gemini-cli"),
    "F03": lambda f: _aktiv(f, "koala73/worldmonitor"),
    "F04": lambda f: _aktiv(f, "D4Vinci/Scrapling"),
    "F05": lambda f: _aktiv(f, "ruvnet/ruflo"),
    "F06": lambda f: _aktiv(f, "upstash/context7"),
    "F07": lambda f: _aktiv(f, "ChromeDevTools/chrome-devtools-mcp"),
    "F08": lambda f: _aktiv(f, "DeusData/codebase-memory-mcp"),
    "F09": lambda f: _aktiv(f, "reactive-resume/reactive-resume"),
    "F10": lambda f: _aktiv(f, "bytedance/UI-TARS-desktop"),
    "F11": lambda f: _aktiv(f, "DayuanJiang/next-ai-draw-io"),
    "F12": lambda f: _aktiv(f, "github/github-mcp-server"),
    "F13": lambda f: _aktiv(f, "mksglu/context-mode"),
    "F14": lambda f: _aktiv(f, "oraios/serena"),
    "F15": lambda f: _aktiv(f, "assafelovic/gpt-researcher"),
    "F16": lambda f: _aktiv(f, "activepieces/activepieces"),
    "F17": lambda f: _aktiv(f, "pascalorg/editor"),
    "F18": lambda f: _aktiv(f, "modelcontextprotocol/python-sdk"),
    "F19": lambda f: _aktiv(f, "sansan0/TrendRadar"),
    "F20": lambda f: _aktiv(f, "czlonkowski/n8n-mcp"),
    "F21": lambda f: _inaktiv(f, "0x4m4/hexstrike-ai"),
    "F22": lambda f: _inaktiv(f, "tadata-org/fastapi_mcp"),
    "F23": lambda f: _inaktiv(f, "BrowserMCP/mcp"),
    "F24": lambda f: _inaktiv(f, "Klavis-AI/klavis"),
    "F25": lambda f: _inaktiv(f, "irinabuht12-oss/google-ads-meta-ads-mcp"),
    "F26": lambda f: _inaktiv(f, "speedyapply/JobSpy"),
    "F27": lambda f: _inaktiv(f, "open-webui/mcpo"),
    "F28": lambda f: _inaktiv(f, "FunnyWolf/Viper"),
    "F29": lambda f: _inaktiv(f, "u14app/deep-research"),
    "F30": _f30,
    "F31": _f31,
    "F32": lambda f: _rel_eq(f, "modelcontextprotocol/python-sdk", "v2.0.0") and _rel_eq(f, "modelcontextprotocol/csharp-sdk", "v2.0.0"),
    "F33": lambda f: _major_eq(f, "google-gemini/gemini-cli", 0),
    "F34": lambda f: _major_eq(f, "D4Vinci/Scrapling", 0),
    "F35": lambda f: _major_eq(f, "DeusData/codebase-memory-mcp", 0),
    "F36": lambda f: _major_eq(f, "ruvnet/ruflo", 3),
    "F37": lambda f: _major_eq(f, "modelcontextprotocol/python-sdk", 2) and _major_eq(f, "modelcontextprotocol/typescript-sdk", 2),
    "F38": _f38,
    "F39": _f39,
    "F40": _f40,
    "F41": lambda f: _same_lic(f, "ruvnet/ruflo", "upstash/context7", "MIT"),
    "F42": lambda f: _same_lic(f, "google-gemini/gemini-cli", "ChromeDevTools/chrome-devtools-mcp", "Apache-2.0"),
    "F43": lambda f: _same_lic(f, "n8n-io/n8n", "mksglu/context-mode", "NOASSERTION"),
    "F44": lambda f: _same_lic(f, "koala73/worldmonitor", "nukeop/nuclear", "AGPL-3.0"),
    "F45": lambda f: _same_lic(f, "sansan0/TrendRadar", "1Panel-dev/MaxKB", "GPL-3.0"),
    "F46": lambda f: f("n8n-io/n8n", "lizenz") is not None and f("google-gemini/gemini-cli", "lizenz") is not None and f("n8n-io/n8n", "lizenz") != f("google-gemini/gemini-cli", "lizenz"),
    "F47": lambda f: _higher(f, "n8n-io/n8n", "nukeop/nuclear"),
    "F48": lambda f: _higher(f, "google-gemini/gemini-cli", "microsoft/mcp-for-beginners"),
    "F49": lambda f: _stars(f, "nukeop/nuclear", "5000..20000") and _stars(f, "triggerdotdev/trigger.dev", "5000..20000"),
    "F50": lambda f: _higher(f, "xerj-org/xerj", "u14app/deep-research"),
    "F51": lambda f: _higher(f, "modelcontextprotocol/python-sdk", "modelcontextprotocol/csharp-sdk"),
    "F52": lambda f: _same_lic(f, "modelcontextprotocol/typescript-sdk", "modelcontextprotocol/csharp-sdk", "NOASSERTION"),
    "F53": lambda f: _lic(f, "modelcontextprotocol/python-sdk", "MIT") and _lic(f, "modelcontextprotocol/typescript-sdk", "NOASSERTION"),
    "F54": lambda f: all(_aktiv(f, r) for r in FIVE),
    "F55": _f55,
    "F56": lambda f: all(_aktiv(f, r) and _stars(f, r, ">=20000") for r in REPOS_A),
    "F57": lambda f: _not_arch(f, "n8n-io/n8n") and _aktiv(f, "n8n-io/n8n"),
    "F58": lambda f: _not_arch(f, "google-gemini/gemini-cli") and _aktiv(f, "google-gemini/gemini-cli"),
    "F59": lambda f: _not_arch(f, "github/github-mcp-server") and _aktiv(f, "github/github-mcp-server"),
    "F60": lambda f: _not_arch(f, "0x4m4/hexstrike-ai") and _inaktiv(f, "0x4m4/hexstrike-ai"),
    "F61": lambda f: _not_arch(f, "BrowserMCP/mcp") and _inaktiv(f, "BrowserMCP/mcp"),
    "F62": lambda f: _not_arch(f, "tadata-org/fastapi_mcp") and _inaktiv(f, "tadata-org/fastapi_mcp"),
    "F63": lambda f: _not_arch(f, "Klavis-AI/klavis") and _inaktiv(f, "Klavis-AI/klavis"),
    "F64": lambda f: all(_inaktiv(f, r) for r in REPOS_B),
    "F65": lambda f: all(_not_arch(f, r) for r in REPOS_B),
    "F66": _f66,
    "F67": _f67,
    "F68": lambda f: _newer(f, "n8n-io/n8n", "sansan0/TrendRadar"),
    "F69": lambda f: _newer(f, "google-gemini/gemini-cli", "bytedance/UI-TARS-desktop"),
    "F70": _f70,
    "F71": _f71,
    "F72": lambda f: _newer(f, "assafelovic/gpt-researcher", "bytedance/UI-TARS-desktop"),
    "F73": lambda f: all(_lic(f, r, "AGPL-3.0") for r in AGPL5),
    "F74": lambda f: all(_aktiv(f, r) for r in AGPL5),
    "F75": _f75,
    "F76": lambda f: all(_lic(f, r, "NOASSERTION") for r in NOASS8),
    "F77": lambda f: all(_stars(f, r, ">=20000") for r in ["n8n-io/n8n", "mksglu/context-mode", "oraios/serena", "activepieces/activepieces"]),
    "F78": lambda f: all(_lic(f, r, "NOASSERTION") and _aktiv(f, r) for r in ["n8n-io/n8n", "mksglu/context-mode", "oraios/serena", "activepieces/activepieces", "KnockOutEZ/wigolo"]),
    "F79": lambda f: all(_aktiv(f, r) for r in SDKS),
    "F80": _f80,
    "F81": lambda f: all(_major_eq(f, r, 2) for r in SDKS),
    "F82": _f82,
    "F83": lambda f: _same_lic(f, "microsoft/mcp-for-beginners", "microsoft/flint-chart", "MIT"),
    "F84": lambda f: _aktiv(f, "microsoft/mcp-for-beginners") and _aktiv(f, "microsoft/flint-chart"),
    "F85": lambda f: _higher(f, "microsoft/mcp-for-beginners", "microsoft/flint-chart"),
    "F86": lambda f: _lic(f, "mrexodia/ida-pro-mcp", "MIT") and _lic(f, "bethington/ghidra-mcp", "Apache-2.0"),
    "F87": lambda f: all(_aktiv(f, r) and _stars(f, r, "5000..20000") for r in ["mrexodia/ida-pro-mcp", "bethington/ghidra-mcp"]),
    "F88": _f88,
    "F89": _f89,
    "F90": _f90,
    "F91": _f91,
    "F92": lambda f: _major_eq(f, "assafelovic/gpt-researcher", 3) and _major_eq(f, "ruvnet/ruflo", 3),
    "F93": lambda f: all(_major_eq(f, r, 2) for r in ["n8n-io/n8n"] + SDKS),
    "F94": lambda f: all(_major_eq(f, r, 0) for r in PRE1),
    "F95": lambda f: all(_aktiv(f, r) for r in PRE1),
    "F96": _f96,
    "F97": _f97,
    "F98": lambda f: _higher(f, "koala73/worldmonitor", "mrexodia/ida-pro-mcp"),
    "F99": lambda f: _higher(f, "github/github-mcp-server", "awslabs/mcp") and _lic(f, "github/github-mcp-server", "MIT") and _lic(f, "awslabs/mcp", "Apache-2.0"),
    "F100": lambda f: _same_lic(f, "apify/apify-mcp-server", "firecrawl/firecrawl-mcp-server", "MIT") and _stars(f, "apify/apify-mcp-server", "5000..20000") and _stars(f, "firecrawl/firecrawl-mcp-server", "5000..20000"),
    "F101": lambda f: all(_lic(f, r, "MIT") for r in MCP3),
    "F102": lambda f: all(_aktiv(f, r) for r in MCP3),
    "F103": lambda f: _same_lic(f, "mcp-use/mcp-use", "trailhq/Trail-Code", "MIT"),
    "F104": lambda f: _aktiv(f, "mcp-use/mcp-use") and _aktiv(f, "trailhq/Trail-Code"),
    "F105": lambda f: _aktiv(f, "irinabuht12-oss/marketing-skills") and _inaktiv(f, "irinabuht12-oss/google-ads-meta-ads-mcp"),
    "F106": lambda f: _lic(f, "Ryze-AI-Adgent/open-seo-mcp-skills", "MIT") and _not_arch(f, "Ryze-AI-Adgent/open-seo-mcp-skills") and _stars(f, "Ryze-AI-Adgent/open-seo-mcp-skills", "5000..20000"),
    "F107": _f107,
    "F108": lambda f: _same_lic(f, "DayuanJiang/next-ai-draw-io", "bytedance/UI-TARS-desktop", "Apache-2.0") and _stars(f, "DayuanJiang/next-ai-draw-io", ">=20000") and _stars(f, "bytedance/UI-TARS-desktop", ">=20000"),
    "F109": lambda f: all(_lic(f, r, "MIT") and _stars(f, r, ">=20000") for r in MIT9),
    "F110": lambda f: all(_aktiv(f, r) for r in MIT9),
    "F111": _f111,
    "F112": lambda f: all(_not_arch(f, r) for r in REPOS_A),
    "F113": lambda f: _same_lic(f, "TabularisDB/tabularis", "clidey/whodb", "Apache-2.0"),
    "F114": lambda f: _aktiv(f, "TabularisDB/tabularis") and _aktiv(f, "clidey/whodb"),
    "F115": _f115,
    "F116": lambda f: _same_lic(f, "open-metadata/OpenMetadata", "ccfos/nightingale", "Apache-2.0") and _stars(f, "open-metadata/OpenMetadata", "5000..20000") and _stars(f, "ccfos/nightingale", "5000..20000"),
    "F117": lambda f: _same_lic(f, "Evil0ctal/Douyin_TikTok_Download_API", "google-gemini/gemini-cli", "Apache-2.0") and _stars(f, "Evil0ctal/Douyin_TikTok_Download_API", ">=20000") and _stars(f, "google-gemini/gemini-cli", ">=20000"),
    "F118": lambda f: _aktiv(f, "JerBouma/FinanceToolkit"),
    "F119": lambda f: _aktiv(f, "JerBouma/FinanceToolkit") and _inaktiv(f, "Klavis-AI/klavis"),
    "F120": lambda f: _not_arch(f, "FunnyWolf/Viper") and _inaktiv(f, "FunnyWolf/Viper"),
}
