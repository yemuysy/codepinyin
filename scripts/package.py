"""Create a Windows archive with Rust notices. 创建含 Rust 依赖声明的 Windows 压缩包。"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import re
from subprocess import check_output
from zipfile import ZipFile, ZIP_DEFLATED

ROOT = Path(__file__).resolve().parents[1]
TARGETS = ["x86_64-pc-windows-gnu", "x86_64-pc-windows-msvc"]


def notices(packages, own_id):
    text = [
        "Rust crate licenses for this Windows build / 此 Windows 工具的 Rust 依赖许可",
        "Rime and platform dictionaries are separate. / Rime 引擎与平台词典另行提供。",
    ]
    for package in sorted(packages, key=lambda pkg: pkg["name"]):
        if package["id"] == own_id:
            continue
        if package.get("license") not in {"MIT", "MIT OR Apache-2.0", "Apache-2.0 OR MIT", "Unlicense OR MIT"}:
            raise RuntimeError("复核许可 / Review license " + package["name"])
        path = Path(package["manifest_path"]).parent
        license_file = next(f for f in path.iterdir() if f.name.lower() == "license-mit")
        text.append(f"\n{package['name']} {package['version']}\n" + license_file.read_text(encoding="utf-8"))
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
    files["codepinyin.exe"] = (Path(meta["target_directory"]) / target / "release" / "codepinyin.exe").read_bytes()
    if f'version: "{version}"'.encode() not in files["codepinyin.schema.yaml"]:
        raise RuntimeError("方案与程序版本不一致 / Version mismatch")
    files["THIRD-PARTY.txt"] = notices(meta["packages"], own["id"])
    out.mkdir(parents=True, exist_ok=True)
    archive = out / f"CodePinyin-{version}-windows-x64.zip"
    with ZipFile(archive, "w", compression=ZIP_DEFLATED) as bundle:
        for name, data in files.items():
            bundle.writestr(name, data)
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
    parser.add_argument("--target", choices=TARGETS, default=TARGETS[0], help="Windows 架构 / Windows target")
    parser.add_argument("--tag", help="核验正式版本 / Verify a stable release tag")
    parser.add_argument("--sums", action="store_true", help="写入 SHA256SUMS.txt / Use SHA256SUMS.txt")
    args = parser.parse_args()
    build(args.output, args.target, args.tag, args.sums)
