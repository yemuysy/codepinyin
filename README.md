# CodePinyin · 开发者拼音

**开发分支**　[独立试打窗口](desktop/README.md)在应用内使用 librime，提供新词和双语设置，无需小狼毫。尚未注册系统输入法。下文介绍的是已经发布的独立配置工具。

**Development branch** · The [standalone typing lab](desktop/README.md) uses librime in its own window, with preset terms and bilingual settings. It requires no Weasel installation. System keyboard integration is pending. The remainder of this page describes the released profile utility.

**中文输入，英文标点。** 输入中文注释时保留半角英文符号，需要中文标点时切到「写作」。工具 0.1.1 沿用方案 0.1.0。已在用的原方案无需重装。

**Type Chinese with ASCII punctuation.** Switch to Prose for Chinese punctuation. Utility 0.1.1 keeps profile 0.1.0. Existing users can keep their current profile.

```text
开发 / Code     nihao,ceshi.     你好,测试.
写作 / Prose    nihao,ceshi.     你好，测试。
英文 / English  nihao,ceshi.     nihao,ceshi.
```

以上是候选示例，实际结果取决于现有词典。CodePinyin 是独立的 Rime 方案和按需运行的命令行工具。需要现成的 Rime 客户端、[朙月拼音](https://github.com/rime/rime-luna-pinyin)词典源文件和 OpenCC。包内不含输入法引擎或第三方词典。

Examples assume matching candidates in your dictionary. This standalone Rime profile and on-demand utility require an existing Rime client, the [Luna Pinyin](https://github.com/rime/rime-luna-pinyin) source dictionary and local OpenCC data. The archive contains no input engine or third-party dictionaries.

## 选择压缩包 / Choose your ZIP

从 [Releases](https://github.com/yemuysy/codepinyin/releases) 选择对应系统和处理器的压缩包。先用同一版本的 `SHA256SUMS.txt` 核对下载。工具未签名或公证。建议先在隔离账户试用，遵循系统安全提示。

Choose a build for your OS and CPU from [Releases](https://github.com/yemuysy/codepinyin/releases). Check the ZIP against that release’s `SHA256SUMS.txt`. Builds are unsigned and not notarized. Follow system warnings and try an isolated account first.

| 系统与包名后缀 / Platform | 宿主客户端及限制 / Client and limitations |
|---|---|
| Windows x64 · `windows-x64` | [小狼毫 Weasel](https://github.com/rime/weasel) 菜单中的用户文件夹与安装目录下的 `data`。Select Weasel’s user folder and the installation’s data folder. |
| macOS Apple silicon · `macos-arm64` 或 Intel · `macos-x64` | [鼠须管 Squirrel](https://github.com/rime/squirrel) 用户资料与安装包内实际共享资料路径。核对路径中的链接。Verify Squirrel’s physical user and shared resource directories. |
| Linux x64 · `linux-x64` | [Fcitx 5 Rime](https://github.com/fcitx/fcitx5-rime) 或 [IBus Rime](https://github.com/rime/ibus-rime)。各客户端的用户目录不同。拆分包、沙盒或旧版系统库可能不兼容。Paths differ by client. Split packages, sandboxes or older system libraries may be incompatible. |

手机不能运行这些桌面工具。系统宿主的目录、候选界面和启用方式各有差异。原生打包测试使用合成资料，真实输入体验仍需在对应客户端核对。

These are desktop packages. They do not install mobile keyboards. Profile selection, candidate display and data locations depend on the host. Native package tests use fixtures. Confirm actual typing in your own client.

## 先做只读检查 / Start with a read-only check

解压后在该目录打开终端。路径仅作示例，请换成你核对过的已有本地绝对路径。先用 `guide` 看平台提示，再执行 `check --shared`。只检查共享目录时不需要提供用户路径。两次检查都不写文件。

Extract the ZIP and open a terminal there. Replace the example paths below with existing local absolute paths you have verified. Run `guide`, then check shared resources on their own. Neither check writes any files.

**Windows · PowerShell**

```powershell
.\codepinyin.exe guide
$DataDir = 'D:\Example\Weasel\data'
.\codepinyin.exe check --shared $DataDir
$UserDir = 'D:\Example\RimeUser'
.\codepinyin.exe check --user $UserDir --shared $DataDir
```

**macOS / Linux · Terminal**

```sh
./codepinyin guide
DataDir='/example/RimeData'
./codepinyin check --shared "$DataDir"
UserDir='/example/RimeUser'
./codepinyin check --user "$UserDir" --shared "$DataDir"
```

```text
[通过 / OK]  default.yaml
[通过 / OK]  luna_pinyin.dict.yaml
[通过 / OK]  opencc/t2s.json
```

- 如果 `luna_pinyin.dict.yaml` 声明 `use_preset_vocabulary: true`，还会检查同目录的 `essay.txt`。缺失词频表会影响候选排序。工具检查标准词典头和词频表示例行，无法验证整个词库。该选项为 false 或未声明时不强制要求词频表。
- 共享目录需要这三个文件及转换表引用的非空本地文件。只有编译词典、拆开的 OpenCC 或链接文件可能无法通过。请核对客户端自带的资料，不要删除已有词库或改写共享文件。
- 用户和共享资料目录不能相同、互相嵌套或经过链接。macOS 的 `/var` 等路径可能是链接。请先确认实际目录。存在同名或自定义配置冲突时，工具会停止。
- 预检只检查文件、引用和已知冲突，无法保证词库内容、目录写权限、客户端版本或部署结果。若已有完全相同的工具安装文件，不会重复写入。

When the Luna dictionary declares `use_preset_vocabulary: true`, its folder also needs `essay.txt`. Missing frequency data can distort candidates. The check examines the standard dictionary header and samples the first frequency row. It does not validate every entry. A false or absent flag does not require this table.

Shared data needs the three files above and all referenced nonempty local conversion files. Compiled-only dictionaries, split OpenCC directories or links can fail validation. Confirm the client’s data layout. Preserve existing dictionaries and shared files. Use distinct, non-nested paths without symlinks. macOS may alias paths such as `/var`. Confirm the physical locations. Preflight detects file and configuration conflicts but cannot prove dictionary correctness, write access or successful deployment. Matching installer-owned profiles remain unchanged.

## 安装和启用 / Install and activate

仅在完整检查通过后单独执行。先备份现有配置，记录已选方案。工具只新增 `codepinyin.schema.yaml`。不会改写 `default.custom.yaml`、用户词库、系统输入源或快捷键。

Back up your configuration and note your current selection. Run the matching command only after the full check succeeds. It adds only `codepinyin.schema.yaml`. Existing patches, personal dictionaries, OS input sources and shortcuts remain intact.

```powershell
.\codepinyin.exe install --user $UserDir --shared $DataDir
```

```sh
./codepinyin install --user "$UserDir" --shared "$DataDir"
```

**最后在宿主启用。** 小狼毫中打开「输入法设定」，保留原有方案并勾选「CodePinyin · 开发者拼音」。鼠须管或 Linux 客户端中将 `codepinyin` 加入已有方案列表。若客户端无选择界面，请参照 [Rime 定制指南](https://github.com/rime/home/wiki/CustomizationGuide) 合并配置并保留其他方案。结束当前输入，重新部署，在 Rime 方案菜单中选择 CodePinyin。

**Enable it in the host.** In Weasel settings select CodePinyin while keeping previous profiles. For Squirrel or Linux clients add `codepinyin` to the existing schema list. If the client lacks a picker, consult the [Rime customization guide](https://github.com/rime/home/wiki/CustomizationGuide) and merge with your existing choices. Finish any active composition, redeploy and select CodePinyin in the Rime schema menu.

## 使用和偏好 / Usage and preferences

若宿主折叠了选项，打开 Rime 方案菜单（常见为 F4），再选「中／开／半／简」一类的组合项，展开后选择写作或开发。实际快捷键与文字以宿主为准。

If options are collapsed, open the Rime menu (often F4) and expand the combined state entry, such as “中／开／半／简”, to select Prose or Code. The menu labels and shortcut depend on the host.

| 操作 / Action | 结果 / Result |
|---|---|
| 方案菜单内切换「开发 / Code」与「写作 / Prose」 | 默认开发。半角下同样的 `nihao,ceshi.` 可输出 `你好,测试.` 或 `你好，测试。`。Code is the default. Use half width. |
| 空闲时单按 Shift / Tap Shift without preedit | 中英文切换。组合时单按 Shift 可能提交原拼音，请先选词。Toggle language. During composition Shift may commit raw Pinyin. |
| `xi'an` 与 `xian`，然后空格 / Then Space | 单引号用于分音。需直引号时先选词再按。Apostrophe separates syllables. Commit first for a literal quote. |
| 空格、数字、PgUp/PgDn / Space, digits and paging | 选择或翻页。句号、减号、等号、方括号在开发时用于输入。Select or page without using punctuation keys. |
| Esc、Enter / Escape, Enter | 取消组合、提交原串。Cancel composition or commit raw input. |
| 「简体 / Hans」「繁体 / Hant」 | 默认以 OpenCC 转为简体。Simplified Chinese by default through local OpenCC. |
| 「半角 / Half」 | 开发模式请使用半角。即使开启英文标点，全角仍可能产生 `，．`。Use half width. Full width can override ASCII marks. |

本方案不增加键盘钩子或全局快捷键。应用、系统和已有 Rime 设置仍可能先处理按键、强制英文或保存选项。遇到符号异常，先确认 CodePinyin、中文、开发及半角四项。重新选择方案可能恢复默认值。应用白名单、双拼、额外联想和云同步不在本包内。

No hooks or global shortcuts are added. Existing OS, host and Rime rules can intercept shortcuts, force English or retain options. Check the active profile, language, Code and Half settings. Reselecting the schema may reset defaults. Per-app rules, double Pinyin, extra prediction and sync are outside this package.

## 回退 / Rollback

先切回原方案，在客户端取消启用 CodePinyin。回退只移动本工具安装且内容未变的文件，保留一份 `codepinyin-backup-*/profile.disabled`。手动放置或已修改的文件需要自行核对，不会自动删除。最后重新部署。不要删除整个 Rime 目录或用户词库。

Switch to the previous profile and deselect CodePinyin in the client. Rollback moves only an unchanged, installer-owned file into a new `codepinyin-backup-*/profile.disabled`. Manual or edited profiles require review. Preserve personal data and redeploy afterward.

```powershell
.\codepinyin.exe rollback --user $UserDir
```

```sh
./codepinyin rollback --user "$UserDir"
```

## 隐私与许可 / Privacy and licensing

工具按需退出，不自动查找目录、不注册输入法、不读取剪贴板、不连接网络。方案关闭个人词库学习。客户端自身的同步、记忆和日志请另行确认。原始代码和方案采用 MIT。每个包内 `THIRD-PARTY.txt` 提供 Rust 依赖声明。Rime、OpenCC 和词库保留各自许可。

The utility exits after every command. It does not scan for profiles, register input methods, read the clipboard or connect to a network. Profile learning is disabled. Check host sync, learning and logging settings separately. Original code and profile use MIT. See `THIRD-PARTY.txt` for Rust dependency notices. External clients, OpenCC and dictionaries keep their own licenses.

## 开发和验收 / Development and checks

每次推送分支以及提交合并请求时，四个原生平台分别运行单测、打包和临时目录验收。仅推送匹配版本的正式标签（如 `v0.1.1`）会发布四个 ZIP 和一份 SHA256SUMS.txt。工具与方案分别记录版本，打包前核对方案摘要。

Every branch push and pull request runs native tests, packaging and isolated smoke tests on the four targets. Only a matching stable tag push such as `v0.1.1` can publish four ZIPs and a single SHA256SUMS.txt. The utility and schema are versioned separately. Packaging checks the schema digest.

```sh
# Linux x64 示例 / Linux x64 example
cargo test --locked --release --target x86_64-unknown-linux-gnu
cargo build --locked --release --target x86_64-unknown-linux-gnu --bin codepinyin
python3 scripts/package.py dist --target x86_64-unknown-linux-gnu --sums
python3 scripts/smoke.py dist
```

其他平台请替换目标并为每个包使用独立输出目录。Use a clean folder per target. Other targets are `aarch64-apple-darwin`, `x86_64-apple-darwin`, `x86_64-pc-windows-msvc` and local Windows GNU cross-builds with `x86_64-pc-windows-gnu`. Windows 上使用 `python`。Use `python` on Windows.

Ubuntu x64 已有兼容 librime 1.10.0 开发库时，可用手写样例做隔离引擎测试。The optional synthetic engine test needs a compatible librime 1.10.0 development library on Ubuntu x64.

```sh
lab=$(mktemp -d)
rustc --edition 2021 -O scripts/engine.rs -o "$lab/engine"
(cd "$lab" && ./engine 100000)
```
