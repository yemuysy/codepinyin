# 独立拼音试打 / Standalone Pinyin lab

**开发中，未注册系统输入法。** 本目录是用 Rust、Tauri 和 librime 开发的独立客户端。输入只在试打区生效，无需小狼毫。仓库根目录发布的 0.1.1 仍是旧版配置工具，两者使用不同目录。第三方引擎和词库不在本仓库，也不随配置工具发布。

**In development.** This Rust and Tauri client embeds a private librime session in its typing area. It works without Weasel and does not register a system keyboard. Keep it separate from the published 0.1.1 profile utility at the repository root. The repository and profile downloads omit third-party binaries and dictionaries.

![简中试打界面，合成内容 / Synthetic Chinese typing example](screens/zh-CN.png)
![英文试打界面，合成内容 / Synthetic English typing example](screens/en.png)

## 试打和隐私

1. 用系统英文键盘，在试打区输入 `juequling`。空格选择首词“绝区零”，数字或点击选词，左右键移动组词光标，Page Up 和 Page Down 翻页，Esc 放弃当前组词。
2. “开发”保留英文标点，可试 `nihao,`。“写作”生成中文标点。没有进行组词时，轻按一次 Shift 或点击中英文按钮切换。新词表可以搜索 30 个内置词的汉字或拼音。
3. Ctrl+, 打开设置，可选择跟随系统、简体中文或英文，调大候选字。界面仅记住语言和字号。关闭前自行复制所需文字，试打文本不保存、不上传。个人学习、同步、登录启动和系统监听均未启用。不要在测试版输入真实隐私内容。

## Trying the client

1. With an English system layout, enter `juequling`. Space picks 绝区零. Select candidates by number or click, move inside the composition with Left and Right, turn pages with Page Up and Page Down, or cancel with Esc.
2. Try `nihao,` in Code and Prose to compare ASCII and Chinese punctuation. Tap Shift or the language button outside a composition to enter English. Search 30 preset terms by characters or Pinyin.
3. Ctrl+, opens Settings. Only the display language and candidate size persist. Copy any text you need before closing. The client does not store or upload your draft, learn vocabulary, sync, start at login or listen outside the window. Use synthetic text only.

## 构建与资料 / Build and assets

使用当前稳定版 Rust、目标平台 C 工具链与 Tauri 2 所需系统依赖。Windows x64 设置 `CP_WIN_INCLUDE` 指向 [librime 1.18.0](https://github.com/rime/librime/releases/tag/1.18.0) 对应的 `rime_api.h` 目录。Linux x64 使用 `CP_INCLUDE` 和 1.10.0。先在此目录执行以下命令。使用 GNU Windows 目标前需装好该目标及 MinGW。需要首次联网获取依赖时按开发环境策略操作。

Use stable Rust, a C compiler for your target and Tauri 2 system dependencies. Set `CP_WIN_INCLUDE` to the header directory matching librime 1.18.0 on Windows x64. Linux x64 uses `CP_INCLUDE` for 1.10.0. Install the Windows GNU Rust target and MinGW for the commands below, run from this directory. The initial dependency fetch may need connectivity.

```sh
node tests/strings.cjs
cargo fmt --all --check
cargo build --locked --release --target x86_64-pc-windows-gnu
python3 tests/build_fixture.py --target x86_64-pc-windows-gnu
```

在仅当前测试账户可写的全新目录放程序和所需的 WebView2Loader.dll。只用自行核验来源、许可、版本和摘要的资料。对照 [固定清单](shared.sha256) 和 [运行库摘要](src/bundle.rs) 布置以下文件。不要指向日用输入法、个人词库或共享可写目录。

Create a private writable test directory for the program and required WebView2Loader.dll. Independently check the source, license, version and digest of every asset. Match the [file manifest](shared.sha256) and [runtime digest](src/bundle.rs). Never point the client at a live IME, personal vocabulary or a shared writable directory.

```text
CodePinyin.exe
WebView2Loader.dll
runtime/
  rime.dll                         (Linux x64: librime.so.1.10.0)
  shared/
    default.yaml                   (this directory / 本目录)
    essay.txt                      (rime-essay 0.0~git20230204.e0519d0-1)
    luna_pinyin.dict.yaml          (rime-data-luna-pinyin 0.0~git20230204.79aeae2-4)
    opencc/
      TSCharacters.ocd2            (libopencc1.1 1.1.7+ds1-1ubuntu0.1)
      TSPhrases.ocd2
      t2s.json                     (libopencc-data 1.1.7+ds1-1ubuntu0.1)
```

- 首次启动在子进程编译词库，校验后才切换到当前版本缓存。后续启动复用。同一缓存一次只开一个实例。校验失败先关闭窗口，将当前测试目录内对应的 `cp-cache-版本-指纹` 文件夹移到一旁，再启动重建。保留旧目录供排查。缺资源时核对清单后重试。原生错误需重启试打程序。切勿挪动系统输入法文件。
- First launch compiles in a child process. Subsequent runs reuse a validated versioned cache, one process at a time. For damaged cache output, close the client and move the corresponding `cp-cache-version-fingerprint` directory aside within this private lab before reopening. Keep the old files for diagnosis. For missing assets, verify the input manifest and retry. Native engine failure requires restarting the client. Leave system IME files untouched.

## 测试范围 / Test scope

- `node tests/layout.cjs` 使用 Playwright 和 Chromium 在本地测试合成候选。可设 `CP_PLAYWRIGHT` 与 `CP_CHROME` 指定已有的模块和浏览器。屏幕图和 layout.json 只供本机验收。
- `tests/build_fixture.py` 只在系统临时副本注入测试，产出隐藏的 CodePinyinTest.exe。将测试程序与独立资源放在专用测试目录，工作目录及用户、临时和 WebView2 数据目录各用新建的空目录。运行后检查退出码及工作目录里的 report.json。`--measure` 使测试通过后多停留 24 秒。加 `--product-focus` 让隐藏窗口沿用产品的焦点配置，默认测试则显式关闭聚焦。两种测量分别记录，不能当作前台或常驻输入服务结果。不要把测试程序打包。
- Windows x64 只验过隔离 WebView2 合成输入。Linux 只验过引擎，macOS 尚未接入。系统 TSF 与日常应用、真实按键、读屏、跨屏缩放和长期使用均需后续实测。公开分发前需另核依赖和词库许可。
- Run `node tests/layout.cjs` with Playwright and Chromium for offline mock candidates. Optionally set `CP_PLAYWRIGHT` and `CP_CHROME`. Local output includes screenshots and layout.json.
- The fixture builder injects tests into a temporary copy only. Place CodePinyinTest.exe with private test assets. Use new empty working, profile, temporary and WebView2 data directories. Inspect the exit status and report.json. With `--measure`, successful checks wait 24 seconds before exiting. The optional `--product-focus` retains the product focus configuration instead of explicitly disabling focus. Both fixtures stay hidden. Keep their GPU process readings separate from foreground and resident service results. Never ship this executable.
- Windows x64 checks used synthetic input in an isolated WebView2. Linux coverage is engine-only. macOS, real TSF clients, physical typing, screen readers, mixed-DPI displays and prolonged use remain untested. Audit runtime and data licenses before redistribution.
