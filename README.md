# CodePinyin · 开发者拼音

**输入中文，保留英文符号。** 在中文注释里输入 `nihao,ceshi();`，目标输出为 `你好,测试();`。需要写文章时，在 Rime 方案菜单切换到写作模式即可。中文候选和标点风格分别控制。

**Type Chinese with ASCII punctuation.** Enter `nihao,ceshi();` in a comment to get `你好,测试();`. Select Prose in the Rime menu for Chinese punctuation. Language and punctuation are separate controls.

CodePinyin 是独立 Rime 方案，含按需执行的离线检查工具，优先支持 Windows x64 [小狼毫](https://github.com/rime/weasel)。引擎、系统输入法和词库由本机现有安装提供。当前版本未签名。只在你信任的来源获取，并先在隔离账户试用。

This standalone Rime profile includes an on-demand offline utility for Windows x64 [Weasel](https://github.com/rime/weasel). It requires an existing client, engine and local data. This build is unsigned. Use a trusted source and try an isolated account first.

## 安装与启用 / Installation and activation

1. 准备现有的小狼毫。通过其菜单打开**用户文件夹**，再找到小狼毫安装目录下的 **data** 文件夹。后者需提供 `default.yaml`、[朙月拼音](https://github.com/rime/rime-luna-pinyin) 的 `luna_pinyin.dict.yaml`、`opencc/t2s.json` 及其引用的转换文件。只有预编译词表时检查会停止。无需下载其他词库。
2. 记录原来的输入方案和勾选顺序，备份自己的配置。解压后在该目录打开 PowerShell。把下面两行示例路径换成你核对过的实际绝对路径。先执行 check，检查通过再执行 install。两目录均须已存在，不能相互嵌套。遇到同名个人文件或局部词库覆盖请停止并检查，勿删个人词库。
3. 打开小狼毫的「输入法设定」，保留原有勾选，另勾选「CodePinyin · 开发者拼音」，再重新部署。用你原有的 Rime 方案菜单选择 CodePinyin。默认快捷键通常为 F4 或 Ctrl 加反引号。启用或重新部署前请结束未完成的输入。若缺少入口，参阅 [Rime 定制指南](https://github.com/rime/home/wiki/CustomizationGuide)，不要覆盖现有配置。
4. 也可仅手动放置 `codepinyin.schema.yaml`。确认为新文件后复制到用户文件夹，按第 3 步启用。请在手动和工具两种方式中任选一种。手动安装的文件由你手动移出。

1. Locate Weasel's existing user folder and its separate shared data directory. The shared folder must contain default.yaml, the Luna Pinyin source dictionary, and the local OpenCC t2s.json and referenced files. Compiled-only dictionaries do not pass the check.
2. Record the original profile selection and back up your settings. Extract the ZIP, launch PowerShell in that folder, replace both example paths below, run check first and only then install. Use separate existing local folders. Resolve conflicts manually without deleting personal dictionaries.
3. Keep existing profiles selected in Weasel settings, enable CodePinyin and redeploy. Select it in the Rime menu, usually F4 or Ctrl plus grave accent. Finish any pending input first. Follow the [Rime customization guide](https://github.com/rime/home/wiki/CustomizationGuide) if necessary.
4. Alternatively, manually copy only codepinyin.schema.yaml if its name is unused and follow step 3. Use one installation method. A manual copy needs manual removal.

```powershell
$UserDir = 'D:\Example\RimeUser'
$SharedDir = 'D:\Example\Weasel\data'
.\codepinyin.exe check --user $UserDir --shared $SharedDir
```

检查通过后单独运行 / Run separately after a successful check

```powershell
.\codepinyin.exe install --user $UserDir --shared $SharedDir
```

**检查范围**　check 只读，核对路径、冲突、基础文件是否存在且非空、OpenCC 转换配置及引用文件。它无法保证词典内容正确、客户端版本兼容或部署成功。install 仅新增本工具内嵌的独立方案，遇到相同版本不重复写入。工具不改 default.custom.yaml、weasel.custom.yaml、用户词库、系统输入源或热键。手动确认启用后，Rime 客户端会按自身机制保存方案选择和编译缓存。

**Check coverage**　The utility checks paths, naming conflicts, required nonempty files and referenced OpenCC dictionaries. It cannot prove dictionary correctness, client compatibility or successful deployment. Install only adds the built-in schema without overwriting existing files. It leaves custom settings, dictionaries, OS defaults and shortcuts untouched. The Rime client may store your explicit selections and compiled caches.

## 使用和偏好 / Usage and preferences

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

先切回原输入法。在小狼毫中只取消勾选 CodePinyin 并保留原有方案。使用工具安装且文件未编辑时，执行以下命令将该文件移入用户目录下的新备份文件夹，文件名为 profile.disabled。手动安装、内容变动或不同版本时，工具拒绝移除。请先自行核对，保留改动并仅移出属于本方案的文件。最后重新部署。不要删除整个 Rime 目录、build、用户词库或原有 custom 文件。

Return to the original keyboard, deselect only CodePinyin and retain other profiles. For an unchanged tool-installed profile, run the command below. It moves the file into a fresh backup folder as profile.disabled. Manual copies, edited files and other versions are protected. Review any changes and move only the relevant file yourself if needed. Redeploy. Preserve the Rime folder, build cache, personal dictionaries and custom settings.

```powershell
.\codepinyin.exe rollback --user $UserDir
```

## 隐私、测试和授权 / Privacy, tests and licensing

- 程序只在调用时运行，方案关闭个人词库学习，不读剪贴板，不包含网络、脚本或后台组件。宿主输入法自身的同步、记忆和日志需另行确认。The utility exits after each command. The schema disables personal dictionary learning. No clipboard, script, network or resident component is added. Review the host client's own settings separately.
- 隔离验证覆盖 Windows x64 工具及 Ubuntu librime 1.10.0 合成词表。实际小狼毫、真实基础词典、复杂应用快捷键、上屏时延、长期常驻、macOS 和 Linux 桌面尚未验证。Windows CLI and Ubuntu engine tests use fixtures only. Actual Weasel, real vocabulary, app compatibility, presentation latency, sustained memory and other desktop clients remain unverified.
- 原创代码及配置按 MIT 授权。压缩包提供 Rust 依赖声明，未含 Rime、OpenCC 或第三方词库。这些组件保留各自许可。Original code and schema use MIT. The archive includes Rust notices. Rime, OpenCC and third-party dictionaries retain their own licenses and are not bundled.
- 源码验证 / Source checks · `cargo test --locked` and `cargo clippy --locked --all-targets -- -D warnings`. 在已有 librime 1.10.0 开发库的 Ubuntu x64 上，可从仓库根目录用下面命令在临时目录验证合成数据。Run in a disposable Linux directory with a compatible existing librime 1.10.0 development library. Test fixtures are excluded from the install ZIP.

```bash
lab=$(mktemp -d)
rustc --edition 2021 -O scripts/engine.rs -o "$lab/engine"
(cd "$lab" && ./engine 100000)
```

## 合成示例 / Illustrated command-line example

仅展示命令效果。所有路径由操作者明确指定，执行检查不会启用输入法。These examples use synthetic paths. Checking alone never enables the profile.

```text
> codepinyin.exe check --user D:\Example\RimeUser --shared D:\Example\Weasel\data
依赖文件可用，未安装。完整部署仍需客户端验证。 / Required files present. No installation performed. Verify deployment in the client.

> codepinyin.exe install --user D:\Example\RimeUser --shared D:\Example\Weasel\data
已新增 CodePinyin。请在小狼毫「输入法设定」中保留原方案、勾选 CodePinyin 并重新部署。 / Added CodePinyin. Keep your original profiles, select CodePinyin in Weasel settings, then redeploy.

开发 / Code    nihao,ceshi.    你好,测试.
写作 / Prose   nihao,ceshi.    你好，测试。
英文 / EN      nihao,ceshi.    nihao,ceshi.
```

## 开发者构建 / Developer build

CI 使用 Windows x64 MSVC。仅推送与包版本一致的正式标签（例如 v0.1.0）触发正式发布。产物为单一 ZIP 和 SHA256SUMS.txt。合成测试不安装或切换系统输入法。

CI targets Windows x64 MSVC. Only a matching stable tag push can publish a release with one ZIP and SHA256SUMS.txt. Tests use synthetic folders and never register an IME.

```powershell
cargo test --locked --release --target x86_64-pc-windows-msvc
cargo build --locked --release --target x86_64-pc-windows-msvc --bin codepinyin
python scripts/package.py dist --target x86_64-pc-windows-msvc --sums
```

在 WSL 安装了 Rust Windows GNU 交叉工具链时，用 x86_64-pc-windows-gnu 替换上面的构建和打包目标。Windows 程序请在 Windows 运行。For WSL cross-builds, use x86_64-pc-windows-gnu for the build and packaging commands with an existing GNU toolchain. Run the Windows executable on Windows.
