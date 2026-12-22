# wuwa-urls

鸣潮直链导出器：**只生成 `urls.txt`，不下载任何游戏资源，无 HEAD 探测、无进度条**。

支持正式服与测试服、国际服 / 国服官服 / B服、SD / HD / UHD。自动比对各渠道官方入口版本并选择最高版本，避免命中被 CDN 缓存冻结的旧地址；URL 中的空格自动编码为 `%20`，可直接用于 `curl` / `wget` / IDM。

## 用法

终端下直接运行会显示选择菜单：正式服/测试服 → 地区渠道 → 画质套餐；也可以直接传参跳过菜单：

```text
wuwa-urls.exe                              :: 交互选择
wuwa-urls.exe -s live -r os -b HD          :: 国际服正式服 HD（默认）
wuwa-urls.exe -s live -r cn -b UHD         :: 国服官服 UHD
wuwa-urls.exe -s live -r bili -b SD        :: B服 SD
wuwa-urls.exe -s beta -r os                :: 国际服测试服
wuwa-urls.exe -s live -r os --krapp "C:\Program Files\Wuthering Waves\<版本>\Assets\KRApp.conf"
```

默认在可执行文件同目录生成 `urls.txt`。

## 参数

| 参数                               | 说明                                                     |
| ---------------------------------- | -------------------------------------------------------- |
| `-s, --server <live\|beta>`        | 正式服 / 测试服                                          |
| `-r, --region <os\|cn\|bili>`      | 国际服 / 国服官服 / B服（测试服仅 os / cn）              |
| `-b, --bundle <HD\|SD\|UHD>`       | 画质套餐，默认 HD                                        |
| `-p, --pack <common\|hd\|sd\|uhd>` | 只导出单个资源包，优先于 `--bundle`                      |
| `-c, --cdn <下标>`                 | CDN 下标，默认 0                                         |
| `-o, --out <路径>`                 | 输出路径，默认与 exe 同目录的 `urls.txt`                 |
| `--index-url <URL>`                | 覆盖官方入口（跳过自动选版本）                           |
| `--krapp <路径>`                   | 从本地启动器 `KRApp.conf` 解出最新官方入口并参与版本比对 |
| `--header "名称: 值"`              | 附加请求头，可重复（测试服鉴权使用）                     |
| `--channel <名称>`                 | 旧版配置通道：default / predownload / auto               |
| `-i, --interactive`                | 强制显示选择菜单                                         |
| `-h, --help`                       | 显示帮助                                                 |

环境变量：`WUWA_SERVER`、`WUWA_REGION`、`WUWA_BUNDLE`、`WUWA_PACK`、`WUWA_CDN_INDEX`、`WUWA_OUT`、`WUWA_INDEX_URL`、`WUWA_CHANNEL`、`WUWA_KRAPP`。

## 版本匹配机制

- 每个渠道内置多个官方入口候选（新 `appKey` 路径 + 备用域 + 老路径兜底）。
- 每次运行只请求少量 JSON 元数据，解析 `resourcePacks` 或 `default/predownload` 中的版本号，自动选最高版本；旧地址即使返回 HTTP 200 但内容冻结，也不会被选中。
- 若 Kuro 轮换 `appKey` 导致内置入口失效，可用 `--krapp` 指向本地已更新启动器的 `KRApp.conf`（base64 + XOR 解码）自动取新入口，或用 `--index-url` 手动指定。

## 测试服说明

测试服（Beta - OS / Beta - CN）入口可正常读取版本号（当前 4.0.3），但其资源清单 CDN 返回 **HTTP 401**，需要测试资格账号鉴权，匿名无法导出直链。如持有启动器鉴权请求头，可用 `--header` 传入后重试。

## 构建

```bash
cargo build --release
```

程序只请求 JSON 元数据以拼接直链，不会请求、校验或保存任何游戏资源文件。

## 发布到 GitHub（GitHub Actions 自动打包）

仓库内含 `.github/workflows/release.yml`。推送源码后打 `v*` tag，会自动编译 Windows / Linux / macOS 可执行程序并创建 GitHub Release：

```bash
git init
git add .
git commit -m "feat: wuwa-urls exporter"
git remote add origin https://github.com/<你的用户名>/wuwa-urls.git
git push -u origin main
git tag v1.0.0
git push origin v1.0.0
```

也可以在 GitHub 仓库的 **Actions → Release → Run workflow** 手动触发并指定 tag。

----

本项目基于 [wuwa-downloader](https://github.com/yuhkix/wuwa-downloader)
