use base64::Engine;
use reqwest::{
    Client,
    header::{HeaderName, HeaderValue},
};
use serde_json::Value;
use std::{
    collections::HashSet,
    env, fs,
    io::{self, IsTerminal, Write},
    time::Duration,
};

const LIVE_OS: &[&str] = &[
    "https://prod-alicdn-gamestarter.kurogame.com/launcher/game/50004_P7xcUZnEr1AXIGON25E6KjpOgTlVrg6e/G153/official/index.json",
    "https://prod-volcdn-gamestarter.kurogame.net/launcher/game/50004_P7xcUZnEr1AXIGON25E6KjpOgTlVrg6e/G153/official/index.json",
    "https://prod-alicdn-gamestarter.kurogame.com/launcher/game/G153/50004_obOHXFrFanqsaIEOmuKroCcbZkQRBC7c/index.json",
];
const LIVE_CN: &[&str] = &[
    "https://prod-cn-alicdn-gamestarter.kurogame.com/launcher/game/10003_oLNgHF1CESo51DGHN2odtp40e3oI1HfZ/G152/official/index.json",
    "https://prod-volcdn-gamestarter.kurogame.xyz/launcher/game/10003_oLNgHF1CESo51DGHN2odtp40e3oI1HfZ/G152/official/index.json",
    "https://prod-tencentcdn-gamestarter.kurogame.com/launcher/game/10003_oLNgHF1CESo51DGHN2odtp40e3oI1HfZ/G152/official/index.json",
    "https://prod-cn-alicdn-gamestarter.kurogame.com/launcher/game/G152/10003_Y8xXrXk65DqFHEDgApn3cpK5lfczpFx5/index.json",
];
const LIVE_BILI: &[&str] = &[
    "https://prod-cn-alicdn-gamestarter.kurogame.com/launcher/game/10004_IY6xmlAusbImBjWrpPj1OwNuirXEO44x/G152/bilibili/index.json",
    "https://prod-volcdn-gamestarter.kurogame.xyz/launcher/game/10004_IY6xmlAusbImBjWrpPj1OwNuirXEO44x/G152/bilibili/index.json",
];
const BETA_OS: &[&str] = &[
    "https://prod-alicdn-gamestarter.kurogame.com/launcher/game/G153/50013_HiDX7UaJOXpKl3pigJwVxhg5z1wllus5/index.json",
];
const BETA_CN: &[&str] = &[
    "https://prod-cn-alicdn-gamestarter.kurogame.com/launcher/game/G152/10008_Pa0Q0EMFxukjEqX33pF9Uyvdc8MaGPSz/index.json",
];

#[derive(Clone, Debug)]
pub struct Options {
    pub index_url: Option<String>,
    pub server: Option<String>,
    pub region: Option<String>,
    pub bundle: String,
    pub bundle_explicit: bool,
    pub pack: Option<String>,
    pub cdn_index: usize,
    pub channel: String,
    pub output: Option<String>,
    pub krapp: Option<String>,
    pub headers: Vec<(String, String)>,
    pub interactive: bool,
    pub help: bool,
}

#[derive(Clone, Debug)]
pub struct SourcePlan {
    pub sources: Vec<(String, String)>,
    pub version: String,
    pub label: String,
    pub cdn_url: String,
    pub note: Option<String>,
}

#[derive(Clone, Debug)]
pub struct ExportResult {
    pub index_url: String,
    pub server_label: String,
    pub version: String,
    pub label: String,
    pub cdn_url: String,
    pub urls: Vec<String>,
    pub note: Option<String>,
}

fn env_nonempty(key: &str) -> Option<String> {
    env::var(key)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

pub fn parse_args() -> Result<Options, String> {
    let bundle = env_nonempty("WUWA_BUNDLE");
    let mut opts = Options {
        index_url: env_nonempty("WUWA_INDEX_URL"),
        server: env_nonempty("WUWA_SERVER"),
        region: env_nonempty("WUWA_REGION"),
        bundle_explicit: bundle.is_some(),
        bundle: bundle.unwrap_or_else(|| "HD".to_string()),
        pack: env_nonempty("WUWA_PACK"),
        cdn_index: env_nonempty("WUWA_CDN_INDEX")
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(0),
        channel: env_nonempty("WUWA_CHANNEL").unwrap_or_else(|| "default".to_string()),
        output: env_nonempty("WUWA_OUT"),
        krapp: env_nonempty("WUWA_KRAPP"),
        headers: Vec::new(),
        interactive: false,
        help: false,
    };

    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = |flag: &str| -> Result<String, String> {
            args.next()
                .ok_or_else(|| format!("参数 {} 缺少取值", flag))
        };
        match arg.as_str() {
            "-h" | "--help" => opts.help = true,
            "--interactive" | "-i" => opts.interactive = true,
            "--index-url" => opts.index_url = Some(value("--index-url")?),
            "--server" | "-s" => opts.server = Some(value("--server")?),
            "--region" | "-r" => opts.region = Some(value("--region")?),
            "--bundle" | "-b" => {
                opts.bundle = value("--bundle")?;
                opts.bundle_explicit = true;
            }
            "--pack" | "-p" => opts.pack = Some(value("--pack")?),
            "--cdn" | "-c" => {
                let raw = value("--cdn")?;
                opts.cdn_index = raw
                    .parse::<usize>()
                    .map_err(|_| format!("--cdn 需要非负整数，收到：{}", raw))?;
            }
            "--channel" => opts.channel = value("--channel")?,
            "--out" | "-o" => opts.output = Some(value("--out")?),
            "--krapp" => opts.krapp = Some(value("--krapp")?),
            "--header" => {
                let raw = value("--header")?;
                let (name, val) = raw
                    .split_once(':')
                    .ok_or_else(|| format!("--header 格式应为 \"名称: 值\"，收到：{}", raw))?;
                let name = name.trim();
                let val = val.trim();
                if name.is_empty() {
                    return Err("--header 的请求头名称不能为空".to_string());
                }
                opts.headers.push((name.to_string(), val.to_string()));
            }
            _ => return Err(format!("未知参数：{}（使用 --help 查看用法）", arg)),
        }
    }
    Ok(opts)
}

fn prompt_choice(title: &str, items: &[(&str, &str)]) -> Result<String, String> {
    println!("\n{}", title);
    for (idx, (_, label)) in items.iter().enumerate() {
        println!("  {}. {}", idx + 1, label);
    }
    loop {
        print!("请选择 [1-{}]: ", items.len());
        io::stdout()
            .flush()
            .map_err(|e| format!("刷新输出失败：{}", e))?;
        let mut line = String::new();
        if io::stdin()
            .read_line(&mut line)
            .map_err(|e| format!("读取输入失败：{}", e))?
            == 0
        {
            return Err("输入已结束".to_string());
        }
        if let Ok(n) = line.trim().parse::<usize>()
            && (1..=items.len()).contains(&n)
        {
            return Ok(items[n - 1].0.to_string());
        }
        println!("输入无效，请重新选择");
    }
}

fn normalize_server(raw: &str) -> Result<String, String> {
    match raw.to_ascii_lowercase().as_str() {
        "live" | "official" | "prod" | "正式服" | "stable" => Ok("live".to_string()),
        "beta" | "test" | "测试服" | "ptr" => Ok("beta".to_string()),
        other => Err(format!("未知服务器环境：{}（可选 live / beta）", other)),
    }
}

fn normalize_region(raw: &str, server: &str) -> Result<String, String> {
    match raw.to_ascii_lowercase().as_str() {
        "os" | "global" | "国际服" | "海外服" => Ok("os".to_string()),
        "cn" | "官服" | "国服" => Ok("cn".to_string()),
        "bili" | "bilibili" | "b服" | "哔哩哔哩服" if server == "live" => Ok("bili".to_string()),
        "bili" | "bilibili" | "b服" | "哔哩哔哩服" => {
            Err("测试服没有 B 服，请选择 os 或 cn".to_string())
        }
        other => Err(format!(
            "未知地区渠道：{}（可选 os / cn{}）",
            other,
            if server == "live" { " / bili" } else { "" }
        )),
    }
}

pub fn resolve_selection(opts: &mut Options) -> Result<(), String> {
    let use_menu = opts.interactive
        || (opts.index_url.is_none()
            && io::stdin().is_terminal()
            && (opts.server.is_none() || opts.region.is_none() || !opts.bundle_explicit));

    if let Some(raw) = opts.server.take() {
        opts.server = Some(normalize_server(&raw)?);
    } else if use_menu {
        opts.server = Some(prompt_choice(
            "选择服务器环境：",
            &[("live", "正式服（Live）"), ("beta", "测试服（Beta）")],
        )?);
    } else {
        opts.server = Some("live".to_string());
    }

    let server = opts.server.as_deref().unwrap_or("live");
    if let Some(raw) = opts.region.take() {
        opts.region = Some(normalize_region(&raw, server)?);
    } else if use_menu {
        let items: &[(&str, &str)] = if server == "beta" {
            &[("os", "国际服测试服（OS Beta）"), ("cn", "国服测试服（CN Beta）")]
        } else {
            &[
                ("os", "国际服（Live - OS）"),
                ("cn", "国服官服（Live - CN）"),
                ("bili", "B 服（Live - Bilibili）"),
            ]
        };
        opts.region = Some(prompt_choice("选择地区渠道：", items)?);
    } else {
        opts.region = Some("os".to_string());
    }

    if !opts.bundle_explicit && use_menu {
        let items: &[(&str, &str)] = &[
            ("HD", "HD · 高清"),
            ("SD", "SD · 流畅"),
            ("UHD", "UHD · 极致"),
        ];
        opts.bundle = prompt_choice("选择画质套餐：", items)?;
        opts.bundle_explicit = true;
    }
    opts.bundle = opts.bundle.to_ascii_uppercase();
    Ok(())
}

pub fn server_label(server: &str, region: &str) -> String {
    match (server, region) {
        ("live", "os") => "正式服 / 国际服".to_string(),
        ("live", "cn") => "正式服 / 国服官服".to_string(),
        ("live", "bili") => "正式服 / B服".to_string(),
        ("beta", "os") => "测试服 / 国际服测试服".to_string(),
        ("beta", "cn") => "测试服 / 国服测试服".to_string(),
        _ => format!("{} / {}", server, region),
    }
}

fn candidates_for(server: &str, region: &str) -> &'static [&'static str] {
    match (server, region) {
        ("live", "os") => LIVE_OS,
        ("live", "cn") => LIVE_CN,
        ("live", "bili") => LIVE_BILI,
        ("beta", "os") => BETA_OS,
        ("beta", "cn") => BETA_CN,
        _ => &[],
    }
}

fn version_gt(a: &str, b: &str) -> bool {
    let pa: Vec<u64> = a.split('.').filter_map(|s| s.parse().ok()).collect();
    let pb: Vec<u64> = b.split('.').filter_map(|s| s.parse().ok()).collect();
    for i in 0..pa.len().max(pb.len()) {
        let x = pa.get(i).copied().unwrap_or(0);
        let y = pb.get(i).copied().unwrap_or(0);
        if x != y {
            return x > y;
        }
    }
    false
}

fn version_of(root: &Value) -> String {
    let mut best = String::new();
    if let Some(packs) = root.get("resourcePacks").and_then(Value::as_object) {
        for pack in packs.values() {
            if let Some(v) = pack.get("version").and_then(Value::as_str)
                && version_gt(v, &best)
            {
                best = v.to_string();
            }
        }
    }
    for key in ["default", "predownload"] {
        if let Some(v) = root
            .get(key)
            .and_then(|entry| entry.get("version"))
            .and_then(Value::as_str)
            && version_gt(v, &best)
        {
            best = v.to_string();
        }
    }
    best
}

fn discover_from_krapp(path: &str) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|e| format!("读取启动器配置失败（{}）：{}", path, e))?;
    let b64: String = String::from_utf8_lossy(&bytes)
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    let mut padded = b64;
    while padded.len() % 4 != 0 {
        padded.push('=');
    }
    let decoded = base64::engine::general_purpose::STANDARD
        .decode(padded.as_bytes())
        .map_err(|e| format!("KRApp.conf base64 解码失败：{}", e))?;

    for key in [0x63u8, 0x09u8] {
        let plain: Vec<u8> = decoded.iter().map(|b| b ^ key).collect();
        let Ok(text) = String::from_utf8(plain) else { continue };
        let Ok(cfg) = serde_json::from_str::<Value>(&text) else {
            continue;
        };
        let game = cfg
            .get("games")
            .and_then(Value::as_array)
            .and_then(|a| a.first());
        let url = game
            .and_then(|g| g.get("configUrl").or_else(|| g.get("backUpConfigUrl")))
            .or_else(|| cfg.get("configUrl"))
            .and_then(Value::as_str);
        if let Some(url) = url {
            return Ok(url.trim().to_string());
        }
    }
    Err(format!("未能从 {} 解出 configUrl", path))
}

async fn fetch_json(
    client: &Client,
    url: &str,
    headers: &[(String, String)],
) -> Result<Value, String> {
    let mut request = client.get(url).timeout(Duration::from_secs(30));
    for (name, value) in headers {
        let header_name = HeaderName::from_bytes(name.as_bytes())
            .map_err(|e| format!("非法请求头名称 {}：{}", name, e))?;
        let header_value = HeaderValue::from_str(value)
            .map_err(|e| format!("非法请求头取值 {}：{}", name, e))?;
        request = request.header(header_name, header_value);
    }

    let response = request
        .send()
        .await
        .map_err(|e| format!("请求失败（{}）：{}", url, e))?;
    if !response.status().is_success() {
        return Err(format!(
            "请求失败（{}）：HTTP {}",
            url,
            response.status()
        ));
    }
    let text = response
        .text()
        .await
        .map_err(|e| format!("读取响应失败（{}）：{}", url, e))?;
    serde_json::from_str(&text).map_err(|e| format!("解析 JSON 失败（{}）：{}", url, e))
}

async fn select_official_root(
    client: &Client,
    opts: &Options,
) -> Result<(String, Value, String), String> {
    let mut candidates: Vec<String> = Vec::new();
    if let Some(path) = opts.krapp.as_deref() {
        candidates.push(discover_from_krapp(path)?);
    }
    if let Some(custom) = opts.index_url.as_deref() {
        candidates.insert(0, custom.to_string());
    } else {
        let server = opts.server.as_deref().unwrap_or("live");
        let region = opts.region.as_deref().unwrap_or("os");
        candidates.extend(candidates_for(server, region).iter().map(|u| u.to_string()));
    }
    if candidates.is_empty() {
        return Err("没有可用的官方入口候选".to_string());
    }

    let mut best: Option<(String, Value, String)> = None;
    let mut last_error = String::new();
    for url in candidates {
        match fetch_json(client, &url, &opts.headers).await {
            Ok(root) => {
                let version = version_of(&root);
                if version.is_empty() {
                    last_error = format!("{}：未找到版本字段", url);
                    continue;
                }
                let better = best
                    .as_ref()
                    .map(|(cur, _, _)| version_gt(&version, cur))
                    .unwrap_or(true);
                if better {
                    last_error.clear();
                    best = Some((version, root, url));
                }
            }
            Err(err) => last_error = err,
        }
    }

    best.ok_or_else(|| format!("所有候选官方入口均不可用：{}", last_error))
}

fn join_url(base: &str, path: &str) -> String {
    format!(
        "{}/{}",
        base.trim_end_matches('/'),
        path.trim_start_matches('/')
    )
}

fn sanitize_url(url: &str) -> String {
    url.replace(' ', "%20")
}

fn pick_cdn(root: &Value, entry: Option<&Value>, cdn_index: usize) -> Result<String, String> {
    let list = entry
        .and_then(|e| e.get("cdnList"))
        .or_else(|| root.get("cdnList"))
        .and_then(Value::as_array)
        .ok_or_else(|| "官方配置缺少 cdnList".to_string())?;

    let url = list
        .get(cdn_index)
        .and_then(|item| match item {
            Value::String(s) => Some(s.as_str()),
            _ => item.get("url").and_then(Value::as_str),
        })
        .ok_or_else(|| {
            format!(
                "CDN 下标 {} 越界，可用范围 0..{}",
                cdn_index,
                list.len().saturating_sub(1)
            )
        })?;

    Ok(url.trim_end_matches('/').to_string())
}

fn build_plan(root: &Value, opts: &Options) -> Result<SourcePlan, String> {
    // 3.8+ / 4.0.0 新配置结构
    if let Some(packs) = root.get("resourcePacks").and_then(Value::as_object) {
        let pack_names: Vec<String> = if let Some(pack) = opts.pack.as_deref() {
            if !packs.contains_key(pack) {
                let available: Vec<&str> = packs.keys().map(String::as_str).collect();
                return Err(format!("未知资源包 {}，可用：{}", pack, available.join(", ")));
            }
            vec![pack.to_string()]
        } else {
            let bundle_obj = root
                .get("bundles")
                .and_then(|b| b.get(&opts.bundle))
                .ok_or_else(|| {
                    let available: Vec<String> = root
                        .get("bundles")
                        .and_then(Value::as_object)
                        .map(|m| m.keys().cloned().collect())
                        .unwrap_or_default();
                    format!("未知套餐 {}，可用：{}", opts.bundle, available.join(", "))
                })?;
            bundle_obj
                .get("resourcePacks")
                .and_then(Value::as_array)
                .and_then(|arr| {
                    let names: Vec<String> = arr
                        .iter()
                        .filter_map(Value::as_str)
                        .map(String::from)
                        .collect();
                    (!names.is_empty()).then_some(names)
                })
                .unwrap_or_else(|| packs.keys().cloned().collect())
        };

        let version = pack_names
            .iter()
            .find_map(|name| packs.get(name))
            .and_then(|pack| pack.get("version"))
            .and_then(Value::as_str)
            .unwrap_or("unknown")
            .to_string();
        let cdn_url = pick_cdn(root, None, opts.cdn_index)?;
        let mut sources = Vec::with_capacity(pack_names.len());
        for name in &pack_names {
            let pack = packs
                .get(name)
                .ok_or_else(|| format!("缺少资源包 {}", name))?;
            let index_file = pack
                .get("indexFile")
                .and_then(Value::as_str)
                .ok_or_else(|| format!("资源包 {} 缺少 indexFile", name))?;
            let base_path = pack
                .get("baseUrl")
                .and_then(Value::as_str)
                .ok_or_else(|| format!("资源包 {} 缺少 baseUrl", name))?;
            sources.push((
                join_url(&cdn_url, index_file),
                join_url(&cdn_url, base_path),
            ));
        }
        let label = opts
            .pack
            .as_deref()
            .map(|p| format!("资源包 {}", p))
            .unwrap_or_else(|| format!("套餐 {}", opts.bundle));
        return Ok(SourcePlan {
            sources,
            version,
            label,
            cdn_url,
            note: None,
        });
    }

    // 3.7.x 及测试服旧配置结构
    let default_entry = root.get("default");
    let predownload_entry = root.get("predownload");
    let channel = if opts.channel.eq_ignore_ascii_case("predownload")
        && predownload_entry.is_some()
    {
        "predownload"
    } else if opts.channel.eq_ignore_ascii_case("auto")
        && predownload_entry
            .and_then(|p| p.get("version"))
            .and_then(Value::as_str)
            .is_some()
    {
        "predownload"
    } else if default_entry.is_some() {
        "default"
    } else if predownload_entry.is_some() {
        "predownload"
    } else {
        return Err("配置中既没有 resourcePacks，也没有 default/predownload 通道".to_string());
    };
    let entry = root
        .get(channel)
        .ok_or_else(|| format!("配置缺少 {} 通道", channel))?;

    let version = entry
        .get("version")
        .or_else(|| entry.get("config").and_then(|c| c.get("version")))
        .and_then(Value::as_str)
        .unwrap_or("unknown")
        .to_string();
    let cdn_url = pick_cdn(root, Some(entry), opts.cdn_index)?;
    let index_file = entry
        .get("resources")
        .or_else(|| entry.get("config").and_then(|c| c.get("indexFile")))
        .and_then(Value::as_str)
        .ok_or_else(|| format!("{} 通道缺少 resources/indexFile", channel))?;
    let base_path = entry
        .get("resourcesBasePath")
        .or_else(|| entry.get("config").and_then(|c| c.get("baseUrl")))
        .and_then(Value::as_str)
        .ok_or_else(|| format!("{} 通道缺少 resourcesBasePath/baseUrl", channel))?;

    Ok(SourcePlan {
        sources: vec![(
            join_url(&cdn_url, index_file),
            join_url(&cdn_url, base_path),
        )],
        version,
        label: format!("旧版统一清单（{} 通道）", channel),
        cdn_url,
        note: Some("旧版清单不区分 SD/HD/UHD，导出完整统一资源列表".to_string()),
    })
}

pub async fn collect_urls(client: &Client, opts: &Options) -> Result<ExportResult, String> {
    let (version, root, index_url) = select_official_root(client, opts).await?;
    let plan = build_plan(&root, opts)?;

    let mut urls = Vec::new();
    let mut seen = HashSet::new();
    for (manifest_url, base_url) in plan.sources {
        let manifest = fetch_json(client, &manifest_url, &opts.headers).await?;
        let resources = manifest
            .get("resource")
            .and_then(Value::as_array)
            .ok_or_else(|| format!("资源清单缺少 resource 数组（{}）", manifest_url))?;

        for item in resources {
            let Some(dest) = item.get("dest").and_then(Value::as_str) else {
                continue;
            };
            let url = sanitize_url(&join_url(&base_url, &dest.replace('\\', "/")));
            if seen.insert(url.clone()) {
                urls.push(url);
            }
        }
    }

    if urls.is_empty() {
        return Err("未能从资源清单中提取到任何直链".to_string());
    }

    Ok(ExportResult {
        index_url,
        server_label: server_label(
            opts.server.as_deref().unwrap_or("live"),
            opts.region.as_deref().unwrap_or("os"),
        ),
        version,
        label: plan.label,
        cdn_url: plan.cdn_url,
        urls,
        note: plan.note,
    })
}
