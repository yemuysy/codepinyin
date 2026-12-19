"""Verify an unpacked CLI in a disposable folder. 隔离测试，仅使用合成文件。"""
from hashlib import sha256
from pathlib import Path
from subprocess import check_output, run
from tempfile import TemporaryDirectory
from zipfile import ZipFile
import sys


def verify(folder, wsl=False):
    archive, = folder.glob("CodePinyin-*.zip")
    expected = f"{sha256(archive.read_bytes()).hexdigest()}  {archive.name}\n"
    if (folder / "SHA256SUMS.txt").read_text(encoding="ascii") != expected:
        raise ValueError("摘要不符 / Digest mismatch")
    windows = archive.name.endswith("-windows-x64.zip")
    if windows != (wsl or sys.platform == "win32"):
        raise ValueError("平台不符 / Use the matching platform")
    exe = "codepinyin.exe" if windows else "codepinyin"
    fixtures = Path(__file__).resolve().parents[1] / "tests" / "fixtures"
    with TemporaryDirectory() as tmp:
        # Resolve only this generated test directory. /var can be a symlink on macOS.
        root = Path(tmp).resolve() if sys.platform != "win32" else Path(tmp).absolute()
        with ZipFile(archive) as bundle:
            allowed = {exe, "README.md", "LICENSE", "THIRD-PARTY.txt", "codepinyin.schema.yaml"}
            if set(bundle.namelist()) != allowed or len(bundle.namelist()) != len(allowed) or bundle.testzip():
                raise ValueError("包内容错误 / Unexpected archive")
            if not bundle.getinfo(exe).external_attr >> 16 & 0o100:
                raise ValueError("包内工具不可执行 / Missing executable bit")
            bundle.extractall(root)
        if not windows:
            (root / exe).chmod(0o755)
        user = root / "合成 用户"
        data = root / "Test data"
        user.mkdir()
        (data / "opencc").mkdir(parents=True)
        for src, dest in [
            ("sample-default.txt", "default.yaml"),
            ("sample-dict.txt", "luna_pinyin.dict.yaml"),
            ("local-t2s.json", "opencc/t2s.json"),
            ("chars.txt", "opencc/chars.txt"),
        ]:
            (data / dest).write_bytes((fixtures / src).read_bytes())
        sentinel = user / "default.custom.yaml"
        sentinel.write_bytes(b"sentinel")
        profile = user / "codepinyin.schema.yaml"

        def native_path(path):
            if wsl:
                return check_output(["wslpath", "-w", str(path)], text=True).strip()
            return path

        def cli(*args, ok=True):
            task = run([root / exe, *args], cwd=root, capture_output=True, timeout=10)
            text = (task.stdout + task.stderr).decode("utf-8")
            if ((task.returncode == 0) != ok or not any("一" <= c <= "龥" for c in text)
                    or not any("a" <= c.lower() <= "z" for c in text)):
                raise ValueError("命令结果不符 / Unexpected CLI result " + str(args[0]))
            return text

        user_args = ["--user", native_path(user)]
        shared_args = ["--shared", native_path(data)]
        full = user_args + shared_args
        version = archive.name.split("-")[1]
        host = "Weasel" if windows else "Squirrel" if sys.platform == "darwin" else "Fcitx"
        if f"CodePinyin {version} " not in cli("--version") or host not in cli("guide"):
            raise ValueError("版本或帮助不符 / Wrong binary version or host guidance")
        cli("check", *shared_args)
        dictionary = data / "luna_pinyin.dict.yaml"
        header = dictionary.read_text(encoding="utf-8")
        dictionary.write_text(header.replace("sort: by_weight", "sort: by_weight\nuse_preset_vocabulary: true"), encoding="utf-8")
        for args in [("check", *shared_args), ("check", *full), ("install", *full)]:
            if "essay.txt" not in cli(*args, ok=False) or profile.exists():
                raise ValueError("缺少词频表时预检失效 / Missing frequency data not detected")
        (data / "essay.txt").write_text("你好\t32\n", encoding="utf-8")
        cli("check", *shared_args)
        cli("install", *shared_args, ok=False)
        cli("check", *full)
        if profile.exists():
            raise ValueError("检查发生写入 / Check wrote a profile")
        conflict = user / "codepinyin.custom.yaml"
        conflict.write_bytes(b"conflict")
        cli("check", *full, ok=False)
        cli("install", *full, ok=False)
        if profile.exists() or conflict.read_bytes() != b"conflict":
            raise ValueError("冲突文件被改动 / Conflict was not preserved")
        conflict.unlink()
        cli("install", *full)
        installed = profile.read_bytes()
        if not installed.endswith((root / profile.name).read_bytes()):
            raise ValueError("方案不符 / Installed profile mismatch")
        cli("install", *full)
        profile.write_bytes(installed + b"# edited")
        cli("rollback", *user_args, ok=False)
        if profile.read_bytes() != installed + b"# edited":
            raise ValueError("改动未保留 / Edits no longer intact")
        profile.write_bytes(installed)
        cli("rollback", *user_args)
        backup, = user.glob("codepinyin-backup-*/profile.disabled")
        if profile.exists() or sentinel.read_bytes() != b"sentinel" or backup.read_bytes() != installed:
            raise ValueError("回退错误 / Rollback mismatch")
    print("解包、预检、冲突保护、安装和回退通过 / Archive, preflight, conflict protection, install and rollback passed")


if __name__ == "__main__":
    verify(Path(sys.argv[1]), "--wsl" in sys.argv[2:])
