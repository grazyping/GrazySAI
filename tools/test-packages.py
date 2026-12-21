"""Regression tests for packaging offline help. No compiler or network required."""
from pathlib import Path
from tempfile import TemporaryDirectory
from subprocess import run
import re
import sys
import unittest
import zipfile

TOOLS = Path(__file__).resolve().parent


class PackageTests(unittest.TestCase):
    def setUp(self):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.docs = self.root / "Documentation"
        run([sys.executable, TOOLS / "package-docs.py", self.docs], check=True)

    def test_local_links(self):
        self.assertEqual(len(list(self.docs.glob("*/manual.md"))), 10)
        for path in self.docs.rglob("*.md"):
            self.assertNotRegex(path.name.lower(), r"roadmap|44-plan")
            for url in re.findall(r"\]\(([^)]+)\)", path.read_text(encoding="utf8")):
                if url.startswith(("http:", "https:", "mailto:", "#")):
                    continue
                target = (path.parent / url.split("#")[0]).resolve()
                self.assertTrue(target.is_relative_to(self.docs.resolve()), target)
                self.assertTrue(target.is_file(), (path, url))

    def test_empty_and_missing_executable(self):
        command = [sys.executable, TOOLS / "check-packages.py", self.docs, self.root]
        self.assertNotEqual(run(command, capture_output=True).returncode, 0)
        archive = self.root / "GrazySAI-1.5.2-windows-x86_64.zip"
        run([sys.executable, TOOLS / "mkzip.py", archive, self.docs], check=True)
        self.assertNotEqual(run(command, capture_output=True).returncode, 0)

    def test_release_rejects_standalone_documentation(self):
        archive = self.root / "GrazySAI-1.5.2-Documentation.zip"
        run([sys.executable, TOOLS / "mkzip.py", archive, self.docs], check=True)
        result = run([sys.executable, TOOLS / "check-packages.py", self.docs, self.root], capture_output=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn(b"standalone documentation", result.stderr)

    def test_bundled_krita_plugin(self):
        import shutil
        import tarfile
        command = [sys.executable, TOOLS / "check-packages.py", self.docs, self.root]
        for platform, suffix in (("windows", ".zip"), ("linux", ".tar.gz")):
            with self.subTest(platform=platform):
                package = self.root / f"GrazySAI-1.5.2-{platform}-x86_64"
                archive = self.root / (package.name + suffix)
                shutil.copytree(self.docs, package / "Documentation")
                for program in ("GrazySAI", "GrazySAI-Studio", "GrazySAI-Convert"):
                    (package / (program + (".exe" if platform == "windows" else ""))).write_bytes(b"test")
                plugin = package / "GrazySAI-Krita.zip"
                manual = package / "GrazySAI-Krita.md"
                shutil.copyfile(TOOLS.parent / "plugins/krita/README.md", manual)

                def verify():
                    if platform == "windows":
                        run([sys.executable, TOOLS / "mkzip.py", archive, package], check=True)
                    else:
                        with tarfile.open(archive, "w:gz") as tar:
                            tar.add(package, arcname=package.name)
                    return run(command, capture_output=True)

                self.assertNotEqual(verify().returncode, 0)
                plugin.write_bytes(b"broken")
                self.assertNotEqual(verify().returncode, 0)
                run([sys.executable, TOOLS / "package-krita.py", plugin], check=True)
                result = verify()
                self.assertEqual(result.returncode, 0, result.stderr)
                original = plugin.read_bytes()
                with zipfile.ZipFile(plugin) as z:
                    entries = {name: z.read(name) for name in z.namelist()}
                entries["grazysai_convert/__init__.py"] = b"old version"
                with zipfile.ZipFile(plugin, "w") as z:
                    for name, data in entries.items():
                        z.writestr(name, data)
                self.assertNotEqual(verify().returncode, 0)
                plugin.write_bytes(original)
                manual.write_bytes(b"outdated")
                self.assertNotEqual(verify().returncode, 0)
                archive.unlink()

    def test_krita_uses_host_qt_when_both_bindings_are_installed(self):
        from types import ModuleType
        from unittest.mock import patch

        archive = self.root / "Krita plugin.zip"
        run([sys.executable, TOOLS / "package-krita.py", archive], check=True)
        with zipfile.ZipFile(archive) as z:
            source = z.read("grazysai_convert/__init__.py")
        modules = {"krita": ModuleType("krita")}
        for binding in ("PyQt5", "PyQt6"):
            core = ModuleType(binding + ".QtCore")
            widgets = ModuleType(binding + ".QtWidgets")
            core.QObject = type("QObject", (), {"__module__": core.__name__})
            core.QLocale, core.QProcess = object(), object()
            widgets.QFileDialog, widgets.QMessageBox = object(), object()
            modules.update({binding: ModuleType(binding), core.__name__: core, widgets.__name__: widgets})
        for binding in ("PyQt5", "PyQt6"):
            core = modules[binding + ".QtCore"]
            widgets = modules[binding + ".QtWidgets"]
            modules["krita"].Extension = type("Extension", (core.QObject,), {"__init__": lambda self, parent: None})
            modules["krita"].Krita = type("Krita", (), {"instance": classmethod(lambda cls: cls()),
                                                       "addExtension": lambda self, extension: None})
            with self.subTest(binding=binding), patch.dict(sys.modules, modules):
                namespace = {"__name__": "grazysai_convert"}
                exec(source, namespace)
                self.assertIs(namespace["QProcess"], core.QProcess)
                self.assertIs(namespace["QFileDialog"], widgets.QFileDialog)
                self.assertIs(namespace["QMessageBox"], widgets.QMessageBox)
                self.assertIs(namespace["QLocale"], core.QLocale)

    def test_broken_appimage_is_not_hidden_by_valid_docs(self):
        run([sys.executable, TOOLS / "mkzip.py", self.root / "docs.zip", self.docs], check=True)
        (self.root / "GrazySAI-1.5.2-x86_64.AppImage").write_bytes(b"broken")
        command = [sys.executable, TOOLS / "check-packages.py", self.docs, self.root]
        result = run(command, capture_output=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn(b"invalid x86_64 AppImage header", result.stderr)

    def test_appimage_contents(self):
        import shutil
        import struct
        if not all(shutil.which(tool) for tool in ("mksquashfs", "unsquashfs")):
            self.skipTest("requires squashfs-tools")
        tree = self.root / "AppDir"
        docs = tree / "usr/share/doc/grazysai/Documentation"
        shutil.copytree(self.docs, docs)
        binary = tree / "usr/bin/GrazySAI"
        binary.parent.mkdir(parents=True)
        binary.write_bytes(b"test")
        binary.chmod(0o755)
        launcher = tree / "AppRun"
        launcher.symlink_to("usr/bin/GrazySAI")
        header = bytearray(128)
        header[:11] = b"\x7fELF\x02\x01\x01\x00AI\x02"
        struct.pack_into("<H", header, 18, 62)
        struct.pack_into("<Q", header, 40, 64)
        struct.pack_into("<HH", header, 58, 64, 1)
        image = self.root / "test image.AppImage"
        squash = self.root / "payload"
        command = [sys.executable, TOOLS / "check-packages.py", self.docs, self.root]

        def verify():
            run(["mksquashfs", tree, squash, "-processors", "1", "-noappend"], check=True, capture_output=True)
            image.write_bytes(header + squash.read_bytes())
            return run(command, capture_output=True)

        result = verify()
        self.assertEqual(result.returncode, 0, result.stderr)
        launcher.unlink()
        launcher.symlink_to("missing")
        self.assertIn(b"invalid AppRun", verify().stderr)
        launcher.unlink()
        launcher.symlink_to("usr/bin/GrazySAI")
        next(docs.glob("*/manual.md")).write_bytes(b"bad")
        self.assertIn(b"documentation mismatch", verify().stderr)

    def test_broken_flatpak_is_not_hidden_by_valid_docs(self):
        run([sys.executable, TOOLS / "mkzip.py", self.root / "docs.zip", self.docs], check=True)
        (self.root / "GrazySAI-1.5.1-x86_64.flatpak").write_bytes(b"broken")
        command = [sys.executable, TOOLS / "check-packages.py", self.docs, self.root]
        self.assertNotEqual(run(command, capture_output=True).returncode, 0)

    def test_freebsd_package_uses_only_vm_wrapper(self):
        import os
        import shutil
        root = self.root / "build path"
        tools = root / "tools/freebsd"
        tools.mkdir(parents=True)
        for name in ("mkpkg.sh", "grazysai.desktop"):
            shutil.copy(TOOLS / "freebsd" / name, tools)
        (root / "tools/package-docs.py").symlink_to(TOOLS / "package-docs.py")
        (root / "LICENSE").write_text("sample")
        dist = root / "dist/freebsd"
        dist.mkdir(parents=True)
        (dist / "GrazySAI").write_text("program")
        vm = self.root / "test VM"
        vm.mkdir()
        ssh = vm / "ssh.sh"
        ssh.write_text("""#!/bin/sh
case "$1" in
  true) exit 0 ;;
  "pkg rquery "*) for dep in mesa-libs mesa-dri libX11 libXcursor libXi libXrandr libxkbcommon fontconfig dejavu; do echo "$dep cat/$dep 1"; done ;;
  package=*) exec sh -c "$1" ;;
  *) exit 1 ;;
esac
""")
        pkg = vm / "pkg"
        pkg.write_text("""#!/bin/sh
set -e
test "$1" = create
test -s st/usr/local/share/doc/grazysai/Documentation/ru/manual.md
test -x st/usr/local/bin/GrazySAI
test -s m.ucl
echo diagnostic
echo result >out/grazysai-1.2.3.pkg
exit "$FAIL"
""")
        ssh.chmod(0o755)
        pkg.chmod(0o755)
        env = dict(os.environ, FREEBSD_VM=str(vm), PATH=str(vm) + os.pathsep + os.environ["PATH"])
        command = ["bash", tools / "mkpkg.sh", "1.2.3"]
        output = dist / "grazysai-1.2.3.pkg"
        output.write_bytes(b"previous")
        failure = run(command, env=dict(env, FAIL="1"), capture_output=True)
        self.assertNotEqual(failure.returncode, 0)
        self.assertEqual(output.read_bytes(), b"previous")
        run(command, env=dict(env, FAIL="0"), check=True)
        self.assertEqual(output.read_bytes(), b"result\n")
        self.assertFalse(list(dist.glob(".pkg.*")))

    def test_zip(self):
        archive = self.root / "docs.zip"
        run([sys.executable, TOOLS / "mkzip.py", archive, self.docs], check=True)
        command = [sys.executable, TOOLS / "check-packages.py", self.docs, self.root]
        run(command, check=True)
        with zipfile.ZipFile(archive, "a") as z:
            z.writestr("ROADMAP.md", "forbidden")
        self.assertNotEqual(run(command, capture_output=True).returncode, 0)
        with zipfile.ZipFile(archive, "w") as z:
            z.writestr("Documentation/ru/manual.md", "incomplete")
        self.assertNotEqual(run(command, capture_output=True).returncode, 0)


if __name__ == "__main__":
    unittest.main()
