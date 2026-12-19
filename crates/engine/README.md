# CodePinyin Engine

## 简体中文

面向桌面宿主的可选 Rust 输入引擎模块。只处理宿主传入的逻辑键，无键盘钩子、剪贴板、联网、注册、开机启动和个人词库访问。不含原生库、头文件、词表和转换数据。仅支持分别验过的 Linux 与 Windows x86-64 运行库及匹配头文件。

- 默认关闭原生功能，公开输入键、结果和双语错误类型。启用 `librime` 特性后通过小型 C 桥接层使用对应平台的官方接口表。Linux 构建需环境变量 CP_INCLUDE 指向 librime 1.10.0 的 rime_api.h 目录。Windows 构建需 CP_WIN_INCLUDE 指向 1.18.0 对应目录，目标工具链需 C 编译器。
- 宿主准备独立、受信且仅当前用户可写的绝对路径。直接子项包含 Linux 的 librime.so.1.10.0 或 Windows 的 rime.dll，shared 目录放公共词典、essay.txt、预设与 OpenCC，user 目录放 CodePinyin 0.1.1 方案和默认列表。可在 user 里成对提供已核验的 codepinyin.custom.yaml 和 codepinyin_plus.dict.yaml。扩展补丁禁用用户词库。绝不把个人输入法目录或网页传入的路径交给引擎。
- 依赖和资料由宿主按可信清单逐项验证，保证目录无外部写入方，防止链接替换和同时部署。适配器额外核对主库、方案、扩展补丁和词表的固定摘要，检查 API、版本、编译后方案和指定缓存。预编译缓存需宿主另行保护。切换版本须重核来源、ABI、许可和回归。
- 首次在单独进程用 Startup::Deploy，退出后日常工作进程以 Startup::Reuse 复用缓存。准备、调用与销毁均在同一工作线程。每个进程只初始化一次，复用 Engine::new_session，遇到原生失败由宿主回收工作进程。Drop 配对销毁会话和引擎，原生模块保留到进程退出。
- Engine::input 每次返回拥有字符串的 Snapshot。仅上屏 committed 一次。若 consumed 为假，宿主再转发原键。候选用本次 revision 和从零开始的下标选择，过期结果必须丢弃。取消用 cancel。set_ascii_punct 在空闲时切换开发与写作，组合时返回 CompositionActive，保留候选。光标按 UTF-8 字节计。
- 手工运行 engine_probe 只允许使用可信一次性测试副本，在副本根目录建立空白标志文件 .codepinyin-engine-lab。让测试进程工作目录指向副本，HOME、配置、用户和临时目录指向隔离子目录。依次以 deploy 与 reuse 参数运行两个独立进程。reject 模式只用于专门制作的错误摘要副本。不要在日用配置上测试。

## English

An optional Rust adapter for logical input supplied by a desktop host. It uses no keyboard hooks, clipboard, networking, system registration, startup items or personal input data. No headers, native modules, dictionaries or conversion data are included. Only the verified Linux and Windows x86-64 runtime builds and matching headers are supported.

- The default build exposes keys, snapshots and bilingual errors without native dependencies. Enable the librime feature to use the platform ABI shim. Provide a C compiler and CP_INCLUDE for the directory containing Linux librime 1.10.0 headers, or CP_WIN_INCLUDE for Windows 1.18.0 headers.
- Use an absolute, dedicated local bundle owned by the current user. Its root holds librime.so.1.10.0 on Linux or rime.dll on Windows. Put dictionary sources, essay.txt, presets and OpenCC in shared. Put CodePinyin 0.1.1 and the default list in user. Optionally add both pinned codepinyin.custom.yaml and codepinyin_plus.dict.yaml inside user. The extension disables learning. Never pass a personal profile or a path from a webview.
- The host must verify dependencies, data files and caches against trusted manifests, prevent concurrent deployment and exclude untrusted writers and links. The adapter also pins the main library, schema, patch and extension by digest and checks the API, version, compiled profile and selected table. Recheck provenance, ABI, licensing and behavior before changing versions.
- Use Startup::Deploy once in a short-lived worker process and exit. Run Startup::Reuse in the normal input worker. Construct, use and drop on the same thread. Initialize only once per process and call new_session when needed. On native failure retire the worker. Drop destroys the session and finalizes the service. The module stays mapped until process exit.
- Each input returns owned UTF-8 strings. Insert committed once. When consumed is false, forward the original key afterwards. Call choose with the current revision and a zero-based candidate index. Discard stale selections. Call cancel to clear composition. Changing Code or Prose punctuation while composing returns CompositionActive without discarding candidates. Cursor values are UTF-8 byte offsets.
- Run engine_probe only in a disposable verified bundle marked with an empty .codepinyin-engine-lab file. Set its working directory to that copy and redirect home, user, config and temporary folders to isolated subdirectories. Run separate processes with deploy and reuse in that order. Use reject only against a deliberately invalid test copy. Never test against daily profiles.

## 构建与检查 / Build and check

```sh
cargo test --offline
cargo test --offline --features librime
cargo clippy --offline --all-targets --features librime -- -D warnings
cargo build --release --offline --example engine_probe --features librime
```
