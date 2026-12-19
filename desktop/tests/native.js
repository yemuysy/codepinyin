// Synthetic events inside an isolated hidden test window only.
// 仅在全新、不可见的测试窗口发送合成指令。
window.addEventListener("load", async () => {
  const start = performance.now();
  const steps = [];
  const values = {};
  const check = (v, tag) => {
    if (!v) throw Error(tag);
    steps.push(tag);
  };
  let failure = "";
  const press = async (value) => {
    editor.dispatchEvent(
      new KeyboardEvent("keydown", {
        key: value,
        bubbles: true,
        cancelable: true,
      }),
    );
    await chain;
  };
  const spell = async (s) => {
    for (const k of s) await press(k);
  };
  try {
    await chain;
    values.readyMs = Math.round(performance.now() - start);
    check(state === "ready", "ready");
    check(!localStorage.length, "clean");
    check(document.querySelectorAll("#rows button").length === 30, "30 terms");
    await spell("juequling");
    check(active() && frame.candidates[0] === "绝区零", "first game");
    await press(" ");
    check(editor.value === "绝区零", "commit");
    await press(",");
    check(editor.value === "绝区零,", "code punctuation");
    await spell("daimabuquan");
    check(frame.candidates[0] === "代码补全", "term");
    $("candidates").firstChild.click();
    await chain;
    check(editor.value.endsWith("代码补全"), "pointer");
    await spell("juequling");
    await press("Escape");
    check(editor.value === "绝区零,代码补全" && !active(), "cancel");
    const text = editor.value;
    const prose = document.querySelector("[value=prose]");
    prose.click();
    await chain;
    check(mode === "prose", "mode");
    await spell("nihao,");
    check(editor.value === text + "你好，", "prose punctuation");
    await spell("yuan");
    const first = frame.candidates[0];
    await press("PageDown");
    check(
      frame.candidates.length && frame.candidates[0] !== first,
      "next page",
    );
    await press("PageUp");
    check(frame.candidates[0] === first, "previous page");
    await press("Escape");
    $("toWords").click();
    $("query").value = "juequ";
    $("query").dispatchEvent(new Event("input"));
    check($("rows").children.length === 1, "filter");
    $("rows").firstChild.click();
    await chain;
    check(frame.candidates[0] === "绝区零", "try selected");
    await press("1");
    check(editor.value.endsWith("绝区零"), "number");
    document.dispatchEvent(
      new KeyboardEvent("keydown", { key: ",", ctrlKey: true }),
    );
    check(dialog.open, "settings");
    for (const value of ["en", "zh"]) {
      $("language").value = value;
      $("language").dispatchEvent(new Event("change"));
      check(
        document.documentElement.lang.startsWith(value),
        "language " + value,
      );
    }
    $("done").click();
    check(!dialog.open, "close settings");
    check(
      localStorage.length === 1 && localStorage.getItem("lang") === "zh",
      "no saved text",
    );
    const baseline = editor.value;
    for (const k of "juequling ")
      editor.dispatchEvent(
        new KeyboardEvent("keydown", {
          key: k,
          bubbles: true,
          cancelable: true,
        }),
      );
    await chain;
    check(editor.value === baseline + "绝区零", "queued keys");
    editor.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Shift", bubbles: true }),
    );
    editor.dispatchEvent(
      new KeyboardEvent("keyup", { key: "Shift", bubbles: true }),
    );
    check(latin, "English mode");
    $("script").click();
    check(!latin, "Pinyin mode");
    await spell("nihao");
    const end = frame.caret;
    await press("ArrowLeft");
    check(
      frame.caret < end && $("preedit").textContent === frame.preedit,
      "caret",
    );
    await press("Escape");
    for (let i = 0; i < 64; i++) send({ kind: "key", value: "n" });
    await Promise.resolve();
    cancelComposition();
    cancelComposition();
    await chain;
    await press("a");
    check(frame.raw === "a" && queue === 0, "queue cancel");
    await press("Escape");
    send({ kind: "mode", code: true });
    await Promise.resolve();
    cancelComposition();
    await chain;
    check(mode === "code", "interleaved mode");
    const queries = [];
    for (let i = 0; i < 36; i++) {
      const t = performance.now();
      await spell("juequling");
      check(frame.candidates[0] === "绝区零", "vote" + i);
      queries.push(performance.now() - t);
      await press("Escape");
    }
    values.n = queries.length;
    values.ipcP95ms = queries.sort((a, b) => a - b)[
      Math.ceil(0.95 * queries.length) - 1
    ];
  } catch (e) {
    failure = String(e).slice(0, 90);
    values.lastError = typeof error === "string" ? error : "native";
  }
  await window.__TAURI__.core.invoke("finish", {
    report: JSON.stringify({ steps, values, failure }),
    passed: failure === "",
  });
});
