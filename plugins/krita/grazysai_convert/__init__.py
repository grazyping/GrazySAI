"""Krita Python extension. Conversion runs in a separate process."""
from pathlib import Path
import os
import shutil
import tempfile

from krita import Extension, Krita

# The parent of QProcess is a Krita Extension. Its QObject and all dialogs
# must use Krita's binding, even if another PyQt is importable as well.
if any(base.__module__ == "PyQt5.QtCore" for base in Extension.__mro__):
    from PyQt5.QtCore import QLocale, QProcess
    from PyQt5.QtWidgets import QFileDialog, QMessageBox
else:
    from PyQt6.QtCore import QLocale, QProcess
    from PyQt6.QtWidgets import QFileDialog, QMessageBox


def label(ru, en):
    return ru if QLocale().name().startswith("ru") else en


TITLE = "GrazySAI Convert"
EXE = "GrazySAI-Convert" + (".exe" if os.name == "nt" else "")


def import_layers(path, window):
    app = Krita.instance()
    doc = app.openDocument(str(path))
    if doc is None:
        raise RuntimeError(label("Krita не открыла ORA", "Krita could not open the ORA file"))
    try:
        doc.waitForDone()
        native = path.with_suffix(".kra")
        if native.exists():
            raise FileExistsError(str(native))
        if not doc.saveAs(str(native)):
            raise RuntimeError(label("Не удалось сохранить KRA", "Could not save KRA"))
        doc.waitForDone()
        if not native.is_file() or not native.stat().st_size:
            raise RuntimeError(str(native))
        if window:
            window.addView(doc)
            return
    except Exception:
        doc.close()
        raise
    doc.close()


class Converter(Extension):
    def __init__(self, parent):
        super().__init__(parent)
        self.jobs = set()

    def setup(self):
        pass

    def createActions(self, window):
        actions = [
            ("start", label("Конвертер…", "Converter…")),
            ("open", label("Открыть со слоями в KRA…", "Open as layered KRA…")),
            ("split", label("Разделить CLIP на PNG и OBJ…", "Split CLIP into PNG and OBJ…")),
            ("choose", label("Выбрать программу конвертера…", "Choose converter executable…")),
        ]
        for mode, text in actions:
            action = window.createAction("grazysai_" + mode, "GrazySAI — " + text, "tools/scripts")
            action.triggered.connect(lambda checked=False, m=mode: self.run(m))

    def executable(self, choose=False):
        app = Krita.instance()
        stored = app.readSetting("GrazySAI", "converter", "")
        if not choose and stored and Path(stored).is_file():
            return stored
        binary = None if choose else shutil.which(EXE)
        if not binary:
            binary, _ = QFileDialog.getOpenFileName(None, EXE, "", EXE + " (" + EXE + ")")
        if binary and not os.access(binary, os.X_OK):
            QMessageBox.warning(None, TITLE, label("Нет права на запуск", "Not executable") + " — " + binary)
            return None
        if binary:
            app.writeSetting("GrazySAI", "converter", binary)
        return binary

    def run(self, mode):
        if mode == "choose":
            self.executable(choose=True)
            return
        binary = self.executable()
        if not binary:
            return
        if mode == "start":
            if not QProcess.startDetached(binary, []):
                QMessageBox.warning(None, TITLE, binary)
            return
        filters = "CLIP (*.clip *.CLIP)" if mode == "split" else "GrazySAI (*.sai2 *.clip *.psd *.psb *.ora *.CLIP *.SAI2 *.PSD *.PSB *.ORA)"
        source, _ = QFileDialog.getOpenFileName(None, TITLE, "", filters)
        if not source:
            return
        folder = QFileDialog.getExistingDirectory(None, TITLE, str(Path(source).parent))
        if not folder:
            return
        try:
            out = Path(tempfile.mkdtemp(prefix="GrazySAI-", dir=folder))
        except OSError as error:
            QMessageBox.warning(None, TITLE, str(error))
            return
        self.convert(binary, mode, source, out)

    def convert(self, binary, mode, source, out):
        proc = QProcess(self)
        self.jobs.add(proc)

        # openDocument and saveAs can run nested Qt event loops. Keep the job
        # alive until import finishes, without handling two terminal signals.
        finishing = False

        def finish(code, *args):
            nonlocal finishing
            if finishing:
                return
            finishing = True
            report = bytes(proc.readAllStandardOutput()).decode("utf-8", "replace")
            report += bytes(proc.readAllStandardError()).decode("utf-8", "replace")
            failure = proc.errorString() if code < 0 else ""
            try:
                if code != 0:
                    raise RuntimeError(report or failure or str(out))
                if mode == "open":
                    files = list(out.glob("*.ora"))
                    if len(files) != 1:
                        raise RuntimeError(label("Не найден результат ORA", "Missing ORA output"))
                    import_layers(files[0], Krita.instance().activeWindow())
                else:
                    folders = [p for p in out.glob("*.split") if p.is_dir()]
                    if len(folders) != 1 or not any(
                        p.is_file() and p.suffix in (".png", ".obj") for p in folders[0].iterdir()
                    ):
                        raise RuntimeError(label(
                            "Нет PNG или OBJ. Проверьте версию GrazySAI-Convert.",
                            "No PNG or OBJ output. Check the GrazySAI-Convert version.",
                        ))
                    QMessageBox.information(None, TITLE, str(folders[0]) + chr(10) + report[:2000])
            except Exception as error:
                QMessageBox.warning(None, TITLE, str(out) + chr(10) + str(error)[:2000])

            finally:
                self.jobs.discard(proc)
                proc.deleteLater()

        proc.finished.connect(finish)
        proc.errorOccurred.connect(lambda error: finish(-1))
        target = "split" if mode == "split" else "ora"
        proc.start(binary, ["--to", target, "--out", str(out), source])


extension = Converter(Krita.instance())
Krita.instance().addExtension(extension)
