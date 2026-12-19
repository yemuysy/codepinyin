"""Verify the unpacked Windows CLI in a disposable folder. 隔离测试，完全使用合成文件。"""
from hashlib import sha256
from pathlib import Path
from subprocess import check_output, run
from tempfile import TemporaryDirectory
from zipfile import ZipFile
import sys


def verify(folder, wsl=False):
    archive, = folder.glob("CodePinyin-*-windows-x64.zip")
    expected = f"{sha256(archive.read_bytes()).hexdigest()}  {archive.name}\n"
    if (folder / "SHA256SUMS.txt").read_text(encoding="ascii") != expected:
        raise ValueError("摘要不符 / Digest mismatch")
    fixtures = Path(__file__).resolve().parents[1] / "tests" / "fixtures"
    with TemporaryDirectory() as tmp:
        root = Path(tmp).absolute()
        with ZipFile(archive) as bundle:
            allowed = {"codepinyin.exe", "README.md", "LICENSE", "THIRD-PARTY.txt", "codepinyin.schema.yaml"}
            if set(bundle.namelist()) != allowed or len(bundle.namelist()) != len(allowed) or bundle.testzip():
                raise ValueError("包内容错误 / Unexpected archive")
            bundle.extractall(root)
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

        def cli(verb):
            args = [root / "codepinyin.exe", verb, "--user", native_path(user)]
            if verb != "rollback":
                args += ["--shared", native_path(data)]
            run(args, cwd=root, check=True, capture_output=True, timeout=10)

        cli("check")
        if profile.exists():
            raise ValueError("检查发生写入 / Check wrote a profile")
        cli("install")
        installed = profile.read_bytes()
        if not installed.endswith((root / profile.name).read_bytes()):
            raise ValueError("方案不符 / Installed profile mismatch")
        cli("install")
        cli("rollback")
        backup, = user.glob("codepinyin-backup-*/profile.disabled")
        if profile.exists() or sentinel.read_bytes() != b"sentinel" or backup.read_bytes() != installed:
            raise ValueError("回退错误 / Rollback mismatch")
    print("解包、安装和回退通过 / Archive, install and rollback passed")


if __name__ == "__main__":
    verify(Path(sys.argv[1]), "--wsl" in sys.argv[2:])
