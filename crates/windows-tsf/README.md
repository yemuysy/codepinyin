# CodePinyin · Windows TSF 编辑适配原型 / Edit adapter

## 简体中文

此 Rust 库供已有 Windows 文本宿主按需编辑。它不安装输入法，没有键盘监听、全局热键、网络或后台服务。上游引擎提供组合结果和候选，适配层不读文档正文。此版本没有可切换的系统输入法或独立设置窗口。界面语言由宿主选择，使用 `Error::message(Language::ZhCn)` 或 `Language::En`。

1. 仅在应用明确请求、确认允许编辑的普通文本框进入。宿主先排除密码、私密、支付、只读、辅助技术独占及不明字段，再向引擎提供内容。受保护或未知字段禁止进入。`FocusLease` 不能自行判定字段用途。使用辅助技术本身不代表独占。
2. 使用宿主已持有的 TSF 线程管理器、当前上下文和有效客户端 ID。在原始单线程单元持有一份焦点授权及一份适配器。宿主必须在失焦、切换字段、外部修改、移动光标或权限变化时立即丢弃授权。重新获得焦点时重新申请。不得将旧候选转给新会话。
3. 仅在允许同步读写的 TSF 回调内调用。单个折叠光标位置可开始组词，修改范围仅限本次组合。每次最多 256 个 UTF-16 单元。不接受空更新、控制符和对象占位符。取消应使用 `Edit::Cancel`。
4. 正常结束时在授权有效且焦点不变时确认或取消，再释放适配器和授权。中断或返回 `Uncertain` 时停止重放，交由宿主处理现有组合并核对内容。失焦后不会通过释放对象补写或删除文本。未支持异步锁、选区替换、多光标和跨编辑器恢复。

## English

This Rust library adapts engine-provided preedit and commit strings to an existing Windows TSF host. It installs nothing and provides no keyboard listener, hotkeys, network access or background process. It does not retrieve document text. There is no system-selectable IME or standalone Settings UI. The host selects the language for `Error::message`.

1. The app must explicitly request an edit and positively identify an ordinary editable field before invoking the engine. Deny passwords, sensitive/payment fields, read-only or unknown contexts and exclusive assistive input. Accessibility use alone is not an exclusive mode. The grant cannot classify a field on its own.
2. Use the host's existing thread manager, context and client ID on the same STA. Keep one lease and adapter per focus interval. Drop the lease immediately on blur, field changes, external edits, caret movement or policy changes. Reacquire on refocus and discard stale candidates.
3. Call only from TSF callbacks allowing synchronous writes. A single collapsed caret starts an owned composition. Each change accepts at most 256 UTF-16 units. Empty updates, control characters and embedded object markers are refused. Use explicit cancellation to clear a composition.
4. Commit or cancel while focus and policy still allow the edit, then release the adapter and lease. On interruption or `Uncertain`, never replay a command. Let the host reconcile its composition and inspect the current text. Dropping objects never triggers cleanup writes. Async locks, selection replacement, multiple carets and cross-editor recovery are unsupported.

## 宿主示例 / Host integration

```rust
#[cfg(windows)]
fn compose(
    manager: windows::Win32::UI::TextServices::ITfThreadMgr,
    context: windows::Win32::UI::TextServices::ITfContext,
    client: u32,
    verified_field: codepinyin_tsf::Field,
) -> Result<(), codepinyin_tsf::Error> {
    use codepinyin_tsf::{Adapter, Edit, FocusLease};
    let lease = FocusLease::request(verified_field)?;
    let mut editor = Adapter::bind(manager, context, client, lease.token())?;
    editor.apply(Edit::Update("ni"))?;
    editor.apply(Edit::Commit("你"))?;
    Ok(())
}
```

实际宿主跨回调保存这两个对象，示例仅说明调用顺序。正式使用前需要验证安全字段判定、真实 TSF 回调时机、宿主兼容性、屏幕阅读器、延迟与内存。

Real hosts retain both objects across callbacks. This example shows ordering only. Validate field classification, TSF callback timing, editor compatibility, screen reader behavior, latency and memory before real use.

## 验证 / Verification

```sh
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo check --locked --target x86_64-pc-windows-gnu
```

在 Windows 运行 `cargo test --locked --release` 可额外验证进程内模拟 COM 宿主。测试不连接系统输入法或日用应用。

On Windows, `cargo test --locked --release` also covers in-process COM test doubles. Tests use synthetic data only, with no live IME or editor.

[RequestEditSession](https://learn.microsoft.com/en-us/windows/win32/api/msctf/nf-msctf-itfcontext-requesteditsession) · [StartComposition](https://learn.microsoft.com/en-us/windows/win32/api/msctf/nf-msctf-itfcontextcomposition-startcomposition) · [SetText](https://learn.microsoft.com/en-us/windows/win32/api/msctf/nf-msctf-itfrange-settext) · [EndComposition](https://learn.microsoft.com/en-us/windows/win32/api/msctf/nf-msctf-itfcomposition-endcomposition)
