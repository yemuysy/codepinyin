"use strict";
const $ = (id) => document.getElementById(id);
const editor = $("editor"),
  dialog = document.querySelector("dialog");
const stored = (key, allowed) => {
  try {
    const v = localStorage.getItem(key);
    if (allowed.includes(v)) return v;
  } catch {}
  return allowed[0];
};
const prefs = {
  lang: stored("lang", ["system", "en", "zh"]),
  size: stored("size", ["normal", "big", "largest"]),
};
const onMac = navigator.platform.startsWith("Mac");
if (onMac) {
  $("options").querySelector("kbd").textContent = "⌘,";
  $("options").setAttribute("aria-keyshortcuts", "Meta+,");
}
const language = () =>
  prefs.lang === "system"
    ? navigator.language.toLowerCase().startsWith("zh")
      ? "zh"
      : "en"
    : prefs.lang;
function t(key, data = {}) {
  const value = messages[key][language() === "zh" ? 0 : 1];
  return value.replace(/\{(\w+)\}/g, (_, name) => data[name]);
}
function save(key, id) {
  const next = $(id).value;
  try {
    localStorage.setItem(key, next);
    prefs[key] = next;
    $("saveError").hidden = true;
  } catch {
    $(id).value = prefs[key];
    $("saveError").hidden = false;
  }
  localize();
}
let frame = { revision: 0, candidates: [], raw: "", preedit: "" },
  mode = "code",
  state = "starting";
let chain = Promise.resolve(),
  queue = 0,
  generation = 0,
  error = null;
let cancelAtEnd = false;
const active = () => !!(frame.raw || frame.preedit);
const word = (entry) => {
  const [term, spelling] = entry;
  const b = document.createElement("button");
  b.className = "row";
  b.setAttribute("aria-label", t("try", { term }) + " " + spelling);
  const a = document.createElement("span");
  a.textContent = term;
  const p = document.createElement("span");
  p.textContent = spelling;
  p.className = "spelling";
  const arrow = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  arrow.setAttribute("viewBox", "0 0 24 24");
  arrow.setAttribute("aria-hidden", "true");
  const path = document.createElementNS(arrow.namespaceURI, "path");
  path.setAttribute("d", "M4 12h15m-6-6 6 6-6 6");
  arrow.append(path);
  b.append(a, p, arrow);
  b.onclick = () => tryTerm(spelling);
  return b;
};
function populate() {
  const q = $("query").value.toLowerCase().replace(/[\s']/g, "");
  const found = terms.filter(
    ([w, p]) => w.includes(q) || p.replaceAll(" ", "").includes(q),
  );
  $("count").textContent = t("count", { n: found.length });
  $("rows").replaceChildren(...found.map(word));
  $("empty").hidden = !!found.length;
}
function localize() {
  document.documentElement.lang = language() === "zh" ? "zh-CN" : "en";
  document.documentElement.dataset.size = prefs.size;
  document
    .querySelectorAll("[data-i]")
    .forEach((el) => (el.textContent = t(el.dataset.i)));
  for (const id of ["editor", "query", "prev", "next", "candidates"])
    $(id).setAttribute("aria-label", t(id));
  editor.placeholder = t("placeholder");
  $("query").placeholder = t("query");
  $("language").value = prefs.lang;
  $("size").value = prefs.size;
  $("examples").replaceChildren(...[terms[0], terms[11], terms[21]].map(word));
  populate();
  paint();
}
function tell(issue) {
  error = issue;
  $("problem").hidden = !issue;
  if (!issue) return;
  const msg =
    typeof issue === "object"
      ? issue[language()]
      : messages[issue]
        ? t(issue)
        : null;
  $("problem").querySelector("span").textContent = msg || t("failed");
  $("retry").hidden = state !== "unavailable";
}
function length() {
  $("length").textContent = t("length", { n: Array.from(editor.value).length });
}
const flyout = $("composition"),
  mirror = document.createElement("div");
mirror.id = "mirror";
mirror.setAttribute("aria-hidden", "true");
$("editorBox").append(mirror);
let latin = false,
  onlyShift = false,
  reposition = false;
function place() {
  if (reposition) return;
  reposition = true;
  requestAnimationFrame(() => {
    reposition = false;
    const open = active() && !$("type").hidden && !dialog.open;
    if (!open) {
      mirror.replaceChildren();
      if (flyout.matches(":popover-open")) flyout.hidePopover();
      flyout.hidden = true;
      return;
    }
    const caret = document.createElement("span");
    caret.textContent = "\u200b";
    const start = editor.selectionStart;
    mirror.replaceChildren(
      document.createTextNode(editor.value.slice(0, start)),
      caret,
      document.createTextNode(editor.value.slice(start)),
    );
    mirror.style.width = editor.clientWidth + "px";
    const rect = caret.getBoundingClientRect(),
      base = editor.getBoundingClientRect();
    mirror.replaceChildren();
    const y = rect.bottom - editor.scrollTop;
    if (
      y < base.top ||
      y > base.bottom ||
      base.bottom < 0 ||
      base.top > innerHeight
    ) {
      if (flyout.matches(":popover-open")) flyout.hidePopover();
      flyout.hidden = true;
      return;
    }
    flyout.hidden = false;
    if (!flyout.matches(":popover-open")) flyout.showPopover();
    const pre = $("preedit"),
      mark = pre.querySelector(".cursor");
    if (mark) {
      const x =
        mark.getBoundingClientRect().left - pre.getBoundingClientRect().left;
      if (x < 0 || x > pre.clientWidth - 3)
        pre.scrollLeft += x - pre.clientWidth / 2;
    }
    const h = flyout.offsetHeight,
      w = flyout.offsetWidth;
    const preferred = y + 8 + h < innerHeight - 6 ? y + 8 : y - 32 - h;
    flyout.style.top =
      Math.max(8, Math.min(innerHeight - h - 8, preferred)) + "px";
    flyout.style.left =
      Math.max(10, Math.min(innerWidth - w - 12, rect.left)) + "px";
  });
}
for (const target of [editor, document.querySelector("main")])
  target.addEventListener("scroll", place, { passive: true });
window.addEventListener("resize", place);
function paint() {
  const busy = active();
  $("status").textContent = t(state);
  $("status").dataset.state = state;
  editor.disabled = state !== "ready";
  $("modes").disabled = busy || state !== "ready" || latin;
  $("script").disabled = busy || state !== "ready";
  $("script").textContent = t(latin ? "latin" : "pinyin") + " ⇧";
  $("script").title = t("switch");
  $("script").setAttribute(
    "aria-label",
    t(latin ? "latin" : "pinyin") + ". " + t("switch"),
  );
  $("script").setAttribute("aria-pressed", String(latin));
  editor.placeholder = busy ? "" : t(latin ? "latinExample" : "placeholder");
  document.querySelector('input[value="' + mode + '"]').checked = true;
  $("punct").textContent = t(mode + "Hint");
  place();
  const preedit = frame.preedit || frame.raw;
  const caret =
    frame.preedit && Number.isInteger(frame.caret)
      ? frame.caret
      : preedit.length;
  const marker = document.createElement("span");
  marker.className = "cursor";
  marker.setAttribute("aria-hidden", "true");
  $("preedit").replaceChildren(
    preedit.slice(0, caret),
    marker,
    preedit.slice(caret),
  );
  $("tip").textContent = t(busy ? "choosing" : latin ? "englishHint" : "hint");
  length();
  const revision = frame.revision;
  $("candidates").replaceChildren(
    ...frame.candidates.map((text, index) => {
      const b = document.createElement("button"),
        num = document.createElement("small");
      num.textContent = index + 1;
      b.append(num, document.createTextNode(text));
      b.addEventListener("mousedown", (e) => e.preventDefault());
      if (index === (frame.highlighted ?? 0)) {
        b.className = "selected";
        b.setAttribute(
          "aria-label",
          t("selected") + " " + (index + 1) + " " + text,
        );
      }
      b.onclick = () => {
        if (revision === frame.revision && !queue) {
          editor.focus();
          send({ kind: "pick", revision, index });
        }
      };
      return b;
    }),
  );
  $("announce").textContent = busy
    ? [frame.preedit, ...frame.candidates].join(" ")
    : "";
  tell(error);
}
function insert(s) {
  if (!s) return;
  const size =
    editor.value.length +
    s.length -
    (editor.selectionEnd - editor.selectionStart);
  if (size > editor.maxLength) {
    tell("full");
    return;
  }
  editor.setRangeText(s, editor.selectionStart, editor.selectionEnd, "end");
  if (editor.selectionEnd === editor.value.length)
    editor.scrollTop = editor.scrollHeight;
}
function pass(key) {
  if (key === "Backspace") {
    const start = editor.selectionStart;
    if (start === editor.selectionEnd && start > 0) {
      const prior = Array.from(editor.value.slice(0, start)).pop();
      editor.setSelectionRange(start - prior.length, start);
    }
    editor.setRangeText("");
    return;
  }
  if (key === "Enter") insert("\n");
  else if (key.length === 1) insert(key);
}
// Serialize key presses. Discard stale replies when the user edits elsewhere.
// 按顺序处理逻辑按键。光标移动后丢弃旧回复。
function send(action) {
  // A full typing queue must still accept one cancellation. Coalesce repeats.
  // 即使输入排队已满，也为取消保留一个位置。相邻取消只保留一次。
  const cancel = action.kind === "cancel";
  if (state === "stopped") return Promise.resolve(false);
  if (cancel && cancelAtEnd) return chain;
  if (!cancel && queue >= 64) {
    tell("busy");
    return Promise.resolve(false);
  }
  cancelAtEnd = cancel;
  if (cancel) ++generation;
  ++queue;
  const current = generation;
  chain = chain
    .then(async () => {
      // Mode changes and initialization own their acknowledgement even after a click.
      // 鼠标点击不会丢失模式切换的应答。
      if (
        state === "stopped" ||
        (current !== generation && !["mode", "begin"].includes(action.kind))
      )
        return false;
      const value = action.value;

      if (value === "Backspace" && !active()) {
        pass(value);
        length();
        return true;
      }
      if (value?.length === 1 && /^[1-9]$/.test(value) && active()) {
        const index = Number(value) - 1;
        if (index >= frame.candidates.length) return false;
        action = { kind: "pick", revision: frame.revision, index };
      }
      const response = await window.__TAURI__.core.invoke("update", { action });
      if (current !== generation && !["mode", "begin"].includes(action.kind))
        return false;
      error = null;
      frame = response;
      if (action.kind === "begin" || action.kind === "mode") {
        mode = action.code ? "code" : "prose";
        state = "ready";
      }
      insert(frame.committed);
      if (!frame.consumed && action.kind === "key") pass(value);
      paint();
      return true;
    })
    .catch((issue) => {
      if (issue === "failed" || issue === "restart" || issue?.fatal) {
        ++generation;
        state = "stopped";
        error = "restart";
        frame = { revision: 0, candidates: [], raw: "", preedit: "" };
        paint();
      } else if (current === generation || action.kind === "begin") {
        if (action.kind === "begin") state = "unavailable";
        error = issue;
        paint();
      }
      return false;
    })
    .finally(() => {
      if (!--queue) cancelAtEnd = false;
    });
  return chain;
}
async function begin() {
  state = "starting";
  error = null;
  paint();
  if (
    (await send({ kind: "begin", code: mode === "code" })) &&
    !dialog.open &&
    !$("type").hidden &&
    document.activeElement === document.body
  )
    editor.focus();
}
function cancelComposition() {
  if (state === "ready" && (active() || queue)) {
    send({ kind: "cancel" });
  }
}
function toggleLanguage() {
  if (active() || queue || state !== "ready") {
    tell("active");
    return;
  }
  latin = !latin;
  error = null;
  paint();
  editor.focus();
}
$("script").onclick = toggleLanguage;
editor.addEventListener("blur", () => {
  onlyShift = false;
});
editor.addEventListener("keyup", (e) => {
  if (e.key === "Shift" && onlyShift && !e.isComposing && e.keyCode !== 229) {
    onlyShift = false;
    toggleLanguage();
  }
});
editor.addEventListener("keydown", (e) => {
  onlyShift =
    e.key === "Shift" &&
    !e.repeat &&
    !e.isComposing &&
    !e.ctrlKey &&
    !e.altKey &&
    !e.metaKey &&
    !active() &&
    !queue;
  if (latin || state !== "ready") return;
  if (
    e.defaultPrevented ||
    e.isComposing ||
    e.metaKey ||
    e.ctrlKey ||
    e.altKey ||
    e.keyCode === 229
  )
    return;
  const key = e.key;
  if (active() || queue) {
    if (key === "Escape") {
      e.preventDefault();
      cancelComposition();
      return;
    }
    if (
      [
        "ArrowLeft",
        "ArrowRight",
        "PageUp",
        "PageDown",
        "Backspace",
        "Enter",
      ].includes(key)
    ) {
      e.preventDefault();
      send({ kind: "key", value: key });
      return;
    }
    if (["ArrowUp", "ArrowDown", "Home", "End", "Delete"].includes(key)) {
      cancelComposition();
      return;
    }
  }
  if (key.length !== 1 || !/[ -~]/.test(key)) return;
  e.preventDefault();
  send({ kind: "key", value: key });
});
for (const event of ["pointerdown", "beforeinput", "compositionstart"])
  editor.addEventListener(event, cancelComposition);
editor.addEventListener("input", length);
for (const [id, key] of [
  ["prev", "PageUp"],
  ["next", "PageDown"],
]) {
  $(id).onmousedown = (e) => e.preventDefault();
  $(id).onclick = () => {
    editor.focus();
    send({ kind: "key", value: key });
  };
}
$("modes").onchange = async (e) => {
  if (state === "ready" && !queue && !active())
    await send({ kind: "mode", code: e.target.value === "code" });
  else paint();
  editor.focus();
};
function show(type) {
  $("type").hidden = !type;
  $("words").hidden = type;
  const current = type ? "toType" : "toWords",
    other = type ? "toWords" : "toType";
  $(current).setAttribute("aria-current", "page");
  $(other).removeAttribute("aria-current");
  document.querySelector("main").scrollTop = 0;
  (type ? editor : $("query")).focus({ preventScroll: true });
  place();
}
async function tryTerm(spelling) {
  show(true);
  if (state !== "ready") return;
  if (queue || active()) {
    tell("active");
    return;
  }
  latin = false;
  paint();
  for (const k of spelling.replaceAll(" ", "")) send({ kind: "key", value: k });
}
$("toType").onclick = () => show(true);
$("toWords").onclick = () => show(false);
$("query").oninput = populate;
$("retry").onclick = begin;
function settings() {
  if (dialog.open) return;
  const restore = document.activeElement;
  dialog.addEventListener(
    "close",
    () => {
      restore?.focus({ preventScroll: true });
      place();
    },
    { once: true },
  );
  dialog.showModal();
  place();
  $("language").focus();
}
$("options").onclick = settings;
document.addEventListener("keydown", (e) => {
  if (e.isComposing || e.keyCode === 229 || e.defaultPrevented) return;
  if (
    (onMac ? e.metaKey : e.ctrlKey) &&
    !e.altKey &&
    !e.shiftKey &&
    e.key === ","
  ) {
    e.preventDefault();
    settings();
  }
});
$("language").onchange = () => save("lang", "language");
$("size").onchange = () => save("size", "size");
window.addEventListener("languagechange", localize);
document
  .querySelectorAll("svg")
  .forEach((i) => i.setAttribute("aria-hidden", "true"));
localize();
begin();
