# CodePinyin · Windows TSF 编辑适配原型 / Edit adapter

## 简体中文

此 Rust 库供已有的 Windows 文本宿主按需使用。它不安装或激活输入法，不监听键盘、不联网、不常驻，也不读取文档正文。候选和组合结果由上游引擎提供。宿主负责界面、设置和语言，使用 `Error::message(Language::ZhCn)` 或 `Language::En`。本库没有可切换的系统输入法。

1. 宿主必须先明确识别普通可编辑文本框并发起请求。拒绝密码、隐私、支付、只读、辅助技术独占及用途不明的字段。使用辅助技术本身不代表独占。[Windows 输入范围](https://learn.microsoft.com/zh-cn/windows/win32/api/inputscope/ne-inputscope-inputscope)只提供用途提示，宿主还须独立核实字段。
2. 在原单线程单元中持有一份 `FocusLease` 和一份 `Adapter`。一份授权只能绑定一次。绑定时监听线程与文档焦点、文档移除及上下文入栈、出栈。为避免误写，同一线程的其他文档栈变化也会撤销授权。订阅失败即拒绝绑定。
3. 在宿主允许同步锁的回调中，**每次送入引擎前**调用 `begin_input()`。同步读锁下检查单个折叠光标和已有组合范围。仅接受明确且唯一的 `IS_TEXT`。拒绝缺失、默认、混合或其他范围。旧版调用者需改用 `apply(permit, edit)`，每次保留原始许可并按序处理。新的请求会作废上一份结果。
4. 写入时在新的同步写锁内核对文档、焦点、用途和插入点。仅限本次组合范围，每次最多 256 个 UTF-16 单元。不接受空更新、控制符或对象占位符。正常结束时在授权仍有效时确认或显式取消。
5. 失焦、切换字段、权限变化、外部编辑或用户移动光标时，宿主须立即丢弃授权、适配器和待处理引擎结果。无窗口线程曾在切换文档时没有收到焦点通知。文档身份比对可识别检查时仍在别处的焦点。若两次检查之间已切回原字段且没有任何通知，必须依赖宿主撤销。回到该字段仍须重新申请。
6. 发生中断或返回 `Uncertain` 时，停止重放，交由宿主核对现有组合。释放对象不会补写或删除文字。未支持异步锁、选区替换、多光标和跨编辑器恢复。

## English

This Rust library works inside an existing Windows TSF host. It neither installs nor activates an input service. It has no keyboard listener, network access, background process or document-text retrieval. The upstream engine supplies preedit and commit text. The host owns Settings and localization through `Error::message`.

1. The host must explicitly request input in a verified editable plain-text field. Exclude password, private, payment, read-only, unknown and exclusive assistive fields. Accessibility use alone does not imply exclusivity. [Windows input scopes](https://learn.microsoft.com/en-us/windows/win32/api/inputscope/ne-inputscope-inputscope) are hints. The host must independently establish permission.
2. Keep one lease and adapter on the original STA. Each lease permits a single binding. Thread and document focus events, document removal and stack changes revoke it. Stack changes elsewhere on the same thread can revoke it too. Incomplete subscriptions prevent binding.
3. In a callback that permits synchronous locks, call `begin_input()` **before each engine request**. The read session checks the collapsed caret and any active composition. Only one explicit `IS_TEXT` is allowed. Missing, default, mixed and other scopes fail closed. Migrate to `apply(permit, edit)` and retain the original permit with the request. Serialize requests because a new one supersedes the old result.
4. Under a fresh synchronous write lock, recheck focus, document, purpose and insertion point. Edits affect only the owned composition. Limit updates to 256 UTF-16 units. Reject empty updates, control characters and object markers. Commit or cancel explicitly while the grant is current.
5. Drop the lease, adapter and pending engine results on blur, field change, external edits, user caret movement or policy changes. A windowless thread in our test changed documents silently. Identity checks detect another target at check time. A silent round trip between checks requires host revocation. Reacquire on return.
6. Never replay after an interruption or `Uncertain`. Let the host reconcile the composition. Dropping objects performs no cleanup writes. Async locks, selection replacement, multiple carets and cross-editor recovery remain unsupported.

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
    let first = editor.begin_input()?;
    editor.apply(first, Edit::Update("ni"))?;
    let second = editor.begin_input()?;
    editor.apply(second, Edit::Commit("你"))?;
    Ok(())
}
```

示例仅说明顺序。实际宿主跨回调持有授权和适配器。许可留在原线程，在读锁返回后再处理引擎请求。每个结果只能交给原目标一次。

This example shows ordering only. Retain the lease and adapter across callbacks. Keep permits on the original thread and run the engine after the read lock has returned. Deliver each result once to the original destination.

## 验证 / Verification

```sh
cargo test --locked --release
cargo clippy --locked --all-targets -- -D warnings
cargo check --locked --target x86_64-pc-windows-gnu
```

普通 Windows 测试使用模拟 COM 编辑宿主。以下可选测试仅适合支持 TSF 的 Windows 桌面环境，使用独立无窗口 STA、自建内存文档、合成字段类型及同步读锁。它禁止激活文本服务及同步键盘布局，不关联任何窗口。真实应用写入、键盘、读屏、系统输入法安装与长期资源仍待验。

Regular Windows tests use a synthetic COM editor. The opt-in Windows desktop test below uses a windowless STA, private in-memory documents, synthetic field metadata and synchronous read sessions. It forbids text-service activation and layout synchronization at initialization, with no window association. Live host writes, physical keys, screen readers, IME setup and long-term resource use remain unverified.

```sh
cargo test --locked --release windows_in_memory_documents -- --ignored --nocapture
```

## 原生接口 / Native references

- [Thread focus](https://learn.microsoft.com/en-us/windows/win32/api/msctf/nn-msctf-itfthreadfocussink) · [Document events](https://learn.microsoft.com/en-us/windows/win32/api/msctf/nn-msctf-itfthreadmgreventsink) · [UnadviseSink](https://learn.microsoft.com/en-us/windows/win32/api/msctf/nf-msctf-itfsource-unadvisesink)
- [ITfInputScope](https://learn.microsoft.com/en-us/windows/win32/api/inputscope/nn-inputscope-itfinputscope) · [GetValue](https://learn.microsoft.com/en-us/windows/win32/api/msctf/nf-msctf-itfreadonlyproperty-getvalue) · [GetInputScopes](https://learn.microsoft.com/en-us/windows/win32/api/inputscope/nf-inputscope-itfinputscope-getinputscopes)
- [RequestEditSession](https://learn.microsoft.com/en-us/windows/win32/api/msctf/nf-msctf-itfcontext-requesteditsession) · [StartComposition](https://learn.microsoft.com/en-us/windows/win32/api/msctf/nf-msctf-itfcontextcomposition-startcomposition) · [SetText](https://learn.microsoft.com/en-us/windows/win32/api/msctf/nf-msctf-itfrange-settext) · [EndComposition](https://learn.microsoft.com/en-us/windows/win32/api/msctf/nf-msctf-itfcomposition-endcomposition)
- [ActivateEx](https://learn.microsoft.com/en-us/windows/win32/api/msctf/nf-msctf-itfthreadmgrex-activateex) · [CreateContext](https://learn.microsoft.com/en-us/windows/win32/api/msctf/nf-msctf-itfdocumentmgr-createcontext) · [ITfContextOwner](https://learn.microsoft.com/en-us/windows/win32/api/msctf/nn-msctf-itfcontextowner)
