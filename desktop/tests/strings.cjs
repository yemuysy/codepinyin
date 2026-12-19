// SPDX-License-Identifier: MIT
// Local strings and the shipped vocabulary must remain in sync.
// 检查双语占位符，词表中的拼音与试打列表保持同步。
const fs = require("node:fs"),
  path = require("node:path"),
  assert = require("node:assert/strict"),
  vm = require("node:vm");
const read = (name) =>
  fs.readFileSync(path.join(__dirname, "..", name), "utf8");
const load = (file, variable) =>
  vm.runInNewContext(
    read("ui/" + file) + "\n" + variable,
    Object.create(null),
    { timeout: 1000 },
  );
const messages = load("messages.js", "messages"),
  terms = load("words.js", "terms");
const placeholders = (s) => (s.match(/\{\w+\}/g) || []).sort();
for (const [key, values] of Object.entries(messages)) {
  assert.equal(values.length, 2, key);
  for (const value of values) assert.ok(value.trim(), key);
  assert.deepEqual(placeholders(values[0]), placeholders(values[1]), key);
}
for (const [, key] of read("ui/index.html").matchAll(/data-i="([^"]+)"/g))
  assert.ok(Object.hasOwn(messages, key), key);
const words = read("codepinyin_plus.dict.yaml")
  .split(/\r?\n/)
  .filter((s) => s.includes("\t"))
  .map((s) => s.split("\t")[1]);
assert.equal(terms.length, 30);
assert.equal(new Set(terms.map(([word]) => word)).size, 30);
assert.deepEqual(Array.from(terms, ([, code]) => code).sort(), words.sort());
console.log(
  Object.keys(messages).length +
    " EN + zh-CN / 中英文 · " +
    words.length +
    " terms / 词条",
);
