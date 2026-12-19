# SPDX-License-Identifier: MIT
"""Build a hidden test binary from a temporary copy. Never patch the product.
从临时副本构建隐藏自测程序，正式产品不编入测试命令。
"""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

desktop = Path(__file__).resolve().parents[1]
repo = desktop.parent
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--target", default="x86_64-pc-windows-gnu",
                    help="Windows x64 toolchain / Windows x64 工具链")
parser.add_argument("--measure", action="store_true",
                    help="Wait 24 s after the checks / 检查后留出 24 秒采样")
parser.add_argument("--product-focus", action="store_true",
                    help="Inherit the app focus flag in the hidden lab / 隐藏窗口沿用产品焦点设置")
args = parser.parse_args()
if args.target not in ("x86_64-pc-windows-gnu", "x86_64-pc-windows-msvc"):
    parser.error("Windows x64 only / 仅限 Windows x64")
output = desktop / "target"
with tempfile.TemporaryDirectory(prefix="codepinyin-fixture-") as tmp:
    root = Path(tmp)
    dest = root / "desktop"
    dest.mkdir()
    for part in ("ui", "icons", "src"):
        shutil.copytree(desktop / part, dest / part)
    for name in ("build.rs", "Cargo.toml", "Cargo.lock", "tauri.conf.json",
                 "shared.sha256", "codepinyin_plus.dict.yaml"):
        shutil.copyfile(desktop / name, dest / name)
    shutil.copyfile(repo / "codepinyin.schema.yaml", root / "codepinyin.schema.yaml")
    engine = root / "crates" / "engine"
    engine.mkdir(parents=True)
    source = repo / "crates" / "engine"
    for part in ("examples", "src"):
        shutil.copytree(source / part, engine / part)
    for name in ("Cargo.toml", "build.rs"):
        shutil.copyfile(source / name, engine / name)

    def patch(name, pattern, replacement):
        path = dest / name
        text = path.read_text(encoding="utf-8")
        if text.count(pattern) != 1:
            raise RuntimeError(f"Unexpected source / 源码已变化 {name}")
        path.write_text(text.replace(pattern, replacement), encoding="utf-8")

    def append(name, fixture):
        with (dest / name).open("a", encoding="utf-8") as f:
            f.write("\n" + (desktop / "tests" / fixture).read_text(encoding="utf-8"))

    patch("Cargo.toml", 'name = "CodePinyin"', 'name = "CodePinyinTest"')
    conf = dest / "tauri.conf.json"
    config = json.loads(conf.read_text(encoding="utf-8"))
    window = config["app"]["windows"][0]
    window.update(visible=False, create=False)
    # Keep both modes reproducible. Focus handling can change WebView GPU retention.
    # 保留两种隐藏测试，焦点处理会影响 WebView GPU 进程内存。
    if not args.product_focus:
        window["focus"] = False
    config["identifier"] += ".fixture"
    conf.write_text(json.dumps(config), encoding="utf-8")
    patch("src/main.rs", ".invoke_handler(tauri::generate_handler![update])",
          ".setup(fixture).invoke_handler(tauri::generate_handler![update,finish])")
    append("src/main.rs", "native/fixture.rs")
    append("ui/app.js", "native.js")
    if args.measure:
        marker = 'await window.__TAURI__.core.invoke("finish",'
        patch("ui/app.js", marker,
              "if (!failure) await new Promise(r => setTimeout(r, 24000));\n" + marker)
    subprocess.run(["cargo", "build", "--offline", "--release", "--locked",
                    "--target", args.target], env={**os.environ, "CARGO_TARGET_DIR": str(output)},
                   cwd=dest, check=True)
    print(output / args.target / "release" / "CodePinyinTest.exe")
