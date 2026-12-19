"""Build an offline profile archive with Rust notices. 创建含 Rust 依赖声明的离线压缩包。"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import re
from subprocess import check_output
from zipfile import ZipFile, ZipInfo, ZIP_DEFLATED

ROOT = Path(__file__).resolve().parents[1]
DEFAULT = "x86_64-pc-windows-gnu"
TARGETS = {
    DEFAULT: "windows-x64",
    "x86_64-pc-windows-msvc": "windows-x64",
    "x86_64-apple-darwin": "macos-x64",
    "aarch64-apple-darwin": "macos-arm64",
    "x86_64-unknown-linux-gnu": "linux-x64",
}


def notices(packages, own_id):
    text = [
        "Rust crate licenses for this build / 此工具的 Rust 依赖许可",
        "Rime and platform dictionaries are separate. / Rime 引擎与平台词典另行提供。",
    ]
    for package in sorted(packages, key=lambda pkg: pkg["name"]):
        if package["id"] == own_id:
            continue
        if package.get("license") not in {"MIT", "MIT OR Apache-2.0", "Apache-2.0 OR MIT", "Unlicense OR MIT", "Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT"}:
            raise RuntimeError("复核许可 / Review license " + package["name"])
        path = Path(package["manifest_path"]).parent
        license_file = next(f for f in path.iterdir() if f.name.lower() == "license-mit")
        text.append(f"\n{package['name']} {package['version']}\n" + license_file.read_text(encoding="utf-8"))
        if (path / "COPYRIGHT").is_file():
            text.append((path / "COPYRIGHT").read_text(encoding="utf-8"))
    return "\n".join(text).encode()


def build(out, target, tag=None, sums=False):
    meta = json.loads(check_output([
        "cargo", "metadata", "--locked", "--offline", "--format-version", "1", "--filter-platform", target,
    ], cwd=ROOT))
    own = next(p for p in meta["packages"] if p["name"] == "codepinyin")
    version = own["version"]
    if tag is not None and (not re.fullmatch(r"v[0-9]+\.[0-9]+\.[0-9]+", tag) or tag != "v" + version):
        raise ValueError("正式标签与版本不一致 / Stable tag mismatch")
    files = {name: (ROOT / name).read_bytes() for name in ("codepinyin.schema.yaml", "README.md", "LICENSE")}
    platform = TARGETS[target]
    binary = "codepinyin.exe" if platform == "windows-x64" else "codepinyin"
    files[binary] = (Path(meta["target_directory"]) / target / "release" / binary).read_bytes()
    profile = own["metadata"]["profile"]
    src = files["codepinyin.schema.yaml"].replace(b"\r\n", b"\n")
    if (sha256(src).hexdigest() != profile["sha256_lf"] or
            f'version: "{profile["version"]}"'.encode() not in src):
        raise RuntimeError("方案版本或摘要异常 / Profile version or digest mismatch")
    files["THIRD-PARTY.txt"] = notices(meta["packages"], own["id"])
    out.mkdir(parents=True, exist_ok=True)
    archive = out / f"CodePinyin-{version}-{platform}.zip"
    with ZipFile(archive, "w", compression=ZIP_DEFLATED) as bundle:
        for name, data in files.items():
            entry = ZipInfo(name)
            entry.create_system = 3
            entry.external_attr = (0o100755 if name == binary else 0o100644) << 16
            bundle.writestr(entry, data, compress_type=ZIP_DEFLATED)
    with ZipFile(archive) as bundle:
        if bundle.testzip() or set(bundle.namelist()) != set(files):
            raise ValueError("包内容不一致 / Archive mismatch")
    digest = sha256(archive.read_bytes()).hexdigest()
    manifest = out / "SHA256SUMS.txt" if sums else archive.with_suffix(".zip.sha256")
    manifest.write_bytes(f"{digest}  {archive.name}\n".encode("ascii"))
    print(digest, archive.name, archive.stat().st_size)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path, nargs="?", default=ROOT / "dist", help="输出目录 / Output folder")
    parser.add_argument("--target", choices=TARGETS, default=DEFAULT, help="Rust 目标平台 / Rust target")
    parser.add_argument("--tag", help="核验正式版本 / Verify a stable release tag")
    parser.add_argument("--sums", action="store_true", help="写入 SHA256SUMS.txt / Use SHA256SUMS.txt")
    args = parser.parse_args()
    build(args.output, args.target, args.tag, args.sums)
