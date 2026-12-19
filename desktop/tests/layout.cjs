// Offline layout test. Only the UI is real here. Native tests run against the engine.
// 离线外观测试，词条为固定样例。真实引擎另用原生窗口验证。
"use strict";
const { chromium } = require(process.env.CP_PLAYWRIGHT || "playwright");
const { pathToFileURL } = require("node:url"),
  { resolve } = require("node:path");
const assert = require("node:assert/strict"),
  fs = require("node:fs");
const url = pathToFileURL(resolve("ui/index.html")).href;
const dir = "screens";
fs.mkdirSync(dir, { recursive: true });
const report = [];
async function run(browser, lang, w, h, tone) {
  const ctx = await browser.newContext({
    locale: lang,
    viewport: { width: w, height: h },
    colorScheme: tone,
    offline: true,
    reducedMotion: "reduce",
  });
  const page = await ctx.newPage();
  const tag = [lang, w, tone].join("-");
  const fail = [];
  page.on("pageerror", (e) => fail.push(String(e)));
  await page.addInitScript(() => {
    let raw = "",
      revision = 0;
    const set = Storage.prototype.setItem;
    Storage.prototype.setItem = function (k, v) {
      if (window.noSave) throw Error("offline");
      return set.call(this, k, v);
    };
    window.__TAURI__ = {
      core: {
        invoke: async (cmd, { action }) => {
          if (cmd !== "update") throw Error("unexpected command");
          if (window.force) throw "assets";
          if (window.halt) throw "restart";
          if (window.hold)
            await new Promise((resolve) => {
              window.resume = resolve;
            });
          if (action.kind === "mode") window.prose = !action.code;
          if (action.kind === "key") raw += action.value;
          else raw = "";
          const full = raw === "juequling";
          const candidates = raw
            ? full
              ? ["绝区零", "攫取", "绝", "决", "觉"]
              : ["绝"]
            : [];
          return {
            revision: ++revision,
            raw,
            preedit: full ? "jue qu ling" : raw,
            candidates,
            highlighted: 0,
            committed: action.kind === "pick" ? "绝区零" : "",
            consumed: true,
          };
        },
      },
    };
  });
  await page.goto(url);
  const check = async () => {
    const over = await page.evaluate(() =>
      [
        document.body,
        document.querySelector("main"),
        ...document.querySelectorAll(
          "section,.bar,.row,aside,dialog,.toolbar,#options,#candidates,.status",
        ),
      ]
        .filter((x) => x.clientWidth > 0 && x.scrollWidth > x.clientWidth + 1)
        .map((x) => x.id || x.className || x.localName),
    );
    assert.deepEqual(over, []);
    const missing = await page.evaluate(() =>
      Object.values(messages).filter(
        ([a, b]) =>
          !a ||
          !b ||
          String(a.match(/\{\w+\}/g)) !== String(b.match(/\{\w+\}/g)),
      ),
    );
    assert.deepEqual(missing, []);
  };
  const shot = async (name) => {
    await check();
    await page.screenshot({ path: dir + "/" + tag + "-" + name + ".png" });
  };
  await page.waitForSelector('#status[data-state="ready"]', { timeout: 3500 });
  await shot("start");
  await page.locator("#examples button").first().click();
  await page.waitForFunction(
    () => document.getElementById("preedit").textContent === "jue qu ling",
  );
  await page.waitForSelector("#composition:popover-open");
  await shot("type");
  await page.evaluate(() =>
    document.dispatchEvent(
      new KeyboardEvent("keydown", {
        isComposing: true,
        key: ",",
        ctrlKey: true,
      }),
    ),
  );
  assert.equal(await page.isVisible("dialog"), false);
  await page.keyboard.press("Control+,");
  await page.waitForSelector("dialog[open]");
  await shot("settings");
  const lang2 = lang.startsWith("zh") ? "en" : "zh";
  await page.selectOption("#language", lang2);
  await page.selectOption("#size", "largest");
  await page.keyboard.press("Escape");
  await page.waitForFunction(() => document.activeElement.id === "editor");
  await page.waitForSelector("#composition:popover-open");
  await shot("large");
  await page.locator("#candidates button").first().click();
  assert.equal(await page.inputValue("#editor"), "绝区零");
  await page.locator("#editor").focus();
  await page.keyboard.press("Shift");
  await page.keyboard.type("src/main.rs");
  assert.equal(await page.inputValue("#editor"), "绝区零src/main.rs");
  await page.keyboard.press("Shift");
  assert.equal(await page.getAttribute("#script", "aria-pressed"), "false");
  await page.locator("#toWords").click();
  await shot("words");
  await page.fill("#query", "juequ");
  assert.equal(await page.locator("#rows button").count(), 1);
  await page.fill("#query", "xxxxx");
  assert.ok(await page.isVisible("#empty"));
  await page.reload();
  await page.waitForSelector('#status[data-state="ready"]');
  assert((await page.getAttribute("html", "lang")).startsWith(lang2));
  assert.equal(await page.getAttribute("html", "data-size"), "largest");
  assert.equal(await page.inputValue("#editor"), "");
  await page.locator("#options").click();
  await page.evaluate(() => (window.noSave = true));
  await page.selectOption("#language", "system");
  assert.ok(await page.isVisible("#saveError"));
  assert.equal(await page.inputValue("#language"), lang2);
  await page.locator("#done").click();
  await page.evaluate(() => {
    window.force = true;
    begin();
  });
  await page.waitForSelector("#retry");
  await check();
  await page.evaluate(() => (window.force = false));
  await page.locator("#retry").click();
  await page.waitForSelector('#status[data-state="ready"]');
  // Force cancellation while a key and a mode switch are already in flight.
  // 在按键和模式切换尚未返回时触发取消。
  const recovered = await page.evaluate(async () => {
    window.hold = true;
    for (let i = 0; i < 64; i++) send({ kind: "key", value: "n" });
    await Promise.resolve();
    cancelComposition();
    cancelComposition();
    window.hold = false;
    window.resume();
    await chain;
    await send({ kind: "key", value: "a" });
    const raw = frame.raw;
    await new Promise((r) =>
      requestAnimationFrame(() => requestAnimationFrame(r)),
    );
    const stale = $("mirror").textContent;
    cancelComposition();
    await chain;
    window.hold = true;
    send({ kind: "mode", code: false });
    await Promise.resolve();
    cancelComposition();
    window.hold = false;
    window.resume();
    await chain;
    return [raw, stale, mode, window.prose, queue];
  });
  assert.deepEqual(recovered, ["a", "", "prose", true, 0]);
  await page.evaluate(async () => {
    window.halt = true;
    await send({ kind: "key", value: "n" });
  });
  assert.equal(await page.getAttribute("#status", "data-state"), "stopped");
  assert(await page.isDisabled("#editor"));
  assert(!(await page.isVisible("#retry")));
  await check();
  assert.deepEqual(fail, []);
  report.push({ lang, w, h, tone, passed: true });
  await ctx.close();
}
(async () => {
  const b = await chromium.launch({
    executablePath: process.env.CP_CHROME || undefined,
    headless: true,
  });
  try {
    for (const tuple of [
      ["zh-CN", 930, 640, "light"],
      ["en-US", 930, 640, "dark"],
      ["zh-CN", 540, 420, "dark"],
      ["en-US", 540, 420, "light"],
      ["zh-CN", 695, 530, "light"],
      ["en-US", 730, 560, "dark"],
    ])
      await run(b, ...tuple);
    fs.writeFileSync("layout.json", JSON.stringify(report, null, 2));
    console.log(report.length + " passed");
  } finally {
    await b.close();
  }
})().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
