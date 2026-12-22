use std::{fs, path::PathBuf, process};
use wuwa_urls::network::{collect_urls, parse_args, resolve_selection};

fn print_help() {
    println!("wuwa-urls - 鸣潮直链导出器（只生成 urls.txt，不下载游戏文件）");
    println!();
    println!("用法：wuwa-urls [选项]");
    println!("直接运行（终端下）可交互选择：正式服/测试服、国际服/国服/B服、SD/HD/UHD；");
    println!("传参运行时不弹菜单，自动匹配所选渠道的最高可用版本。");
    println!();
    println!("选项：");
    println!("  -s, --server <live|beta>      正式服 / 测试服");
    println!("  -r, --region <os|cn|bili>     国际服 / 国服官服 / B服（测试服仅 os / cn）");
    println!("  -b, --bundle <HD|SD|UHD>      画质套餐，默认 HD");
    println!("  -p, --pack <common|hd|sd|uhd> 只导出单个资源包，优先于 --bundle");
    println!("  -c, --cdn <下标>              CDN 下标，默认 0");
    println!("  -o, --out <路径>              输出文件，默认与可执行文件同目录的 urls.txt");
    println!("      --index-url <URL>         覆盖官方配置地址（跳过自动选版本）");
    println!("      --krapp <路径>            从本地 KRApp.conf 解出最新官方入口并参与版本比对");
    println!("      --header \"名称: 值\"       附加请求头，可重复（测试服鉴权时使用）");
    println!("      --channel <名称>          旧版配置通道：default（默认）/ predownload / auto");
    println!("  -i, --interactive             强制显示选择菜单");
    println!("  -h, --help                    显示帮助");
    println!();
    println!("环境变量：WUWA_SERVER / WUWA_REGION / WUWA_BUNDLE / WUWA_PACK / WUWA_CDN_INDEX / WUWA_OUT");
    println!("          WUWA_INDEX_URL / WUWA_CHANNEL / WUWA_KRAPP");
    println!("仅请求少量 JSON 元数据以生成直链，不会请求或保存任何游戏资源文件。");
}

fn resolve_output(raw: Option<&str>) -> PathBuf {
    match raw {
        Some(path) => {
            let path = PathBuf::from(path);
            if path.to_string_lossy().ends_with('/') || path.to_string_lossy().ends_with('\\') {
                path.join("urls.txt")
            } else {
                path
            }
        }
        None => std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(|dir| dir.join("urls.txt")))
            .unwrap_or_else(|| PathBuf::from("urls.txt")),
    }
}

#[tokio::main]
async fn main() {
    let mut opts = match parse_args() {
        Ok(opts) => opts,
        Err(err) => {
            eprintln!("参数错误：{}", err);
            process::exit(2);
        }
    };
    if opts.help {
        print_help();
        return;
    }
    if let Err(err) = resolve_selection(&mut opts) {
        eprintln!("选择失败：{}", err);
        process::exit(2);
    }

    let client = match reqwest::Client::builder().build() {
        Ok(client) => client,
        Err(err) => {
            eprintln!("初始化网络客户端失败：{}", err);
            process::exit(1);
        }
    };

    let result = match collect_urls(&client, &opts).await {
        Ok(result) => result,
        Err(err) => {
            eprintln!("生成直链失败：{}", err);
            if opts.server.as_deref() == Some("beta") {
                eprintln!("提示：测试服资源清单需要测试资格账号鉴权（HTTP 401），匿名无法导出。");
                eprintln!("      可使用 --header 传入启动器鉴权请求头，或选择正式服（--server live）。");
            }
            process::exit(1);
        }
    };

    let output = resolve_output(opts.output.as_deref());
    let content = format!("{}\n", result.urls.join("\n"));
    if let Err(err) = fs::write(&output, content) {
        eprintln!("写入 {} 失败：{}", output.display(), err);
        process::exit(1);
    }

    println!("服务器：{}", result.server_label);
    println!(
        "版本：{} | {} | CDN [{}]: {}",
        result.version, result.label, opts.cdn_index, result.cdn_url
    );
    println!("官方配置：{}", result.index_url);
    if let Some(note) = &result.note {
        println!("说明：{}", note);
    }
    println!("已写出 {} 条直链 -> {}", result.urls.len(), output.display());
}
