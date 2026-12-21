"""Local release signing with the existing GrazySAI key and KDE Secret Service."""
import argparse
import hashlib
import hmac
import os
from pathlib import Path
import re
import subprocess
import tempfile

import gi
gi.require_version("Secret", "1")
from gi.repository import Secret, GLib

# SHA-256 of the DER signer certificate from the published 1.5.1 APK.
CERT = "52d41290869f479df4aec9efc932f0063e9c86c9dd7c2fd809baf7c3cc8cdd1d"
KEY = Path.home() / "grazysai-release.jks"
ALIAS = "grazysai"
ATTR = {"application": "io.github.grazyping.GrazySAI", "alias": ALIAS, "certificate": CERT}
SDK = Path(os.environ.get("ANDROID_HOME", Path.home() / ".local/android-sdk"))
SIGNER = SDK / "build-tools/36.1.0/apksigner"


def password():
    if not KEY.is_file():
        raise SystemExit(f"Нет ключа {KEY}. Восстановите оригинал из резервной копии.")
    saved = Secret.password_lookup_sync(None, ATTR, None)
    for attempt in range(3):
        value = saved
        if not value:
            msg = ("Пароль ключа Android для GrazySAI (grazysai-release.jks). "
                   "После проверки пароль сохранится в системном хранилище KDE.")
            if attempt:
                msg = "Пароль или сертификат не прошёл проверку. " + msg
            dialog = subprocess.run(["kdialog", "--title", "GrazySAI · Подпись Android",
                                     "--password", msg], stdout=subprocess.PIPE)
            if dialog.returncode:
                raise SystemExit("Ввод отменён. Ключ не изменён.")
            value = dialog.stdout.decode().rstrip("\r\n")
        if value:
            result = subprocess.run(["keytool", "-exportcert", "-keystore", KEY, "-alias", ALIAS],
                                    input=(value + "\n").encode(), capture_output=True)
            if result.returncode == 0 and hashlib.sha256(result.stdout).hexdigest() == CERT:
                if not saved:
                    if not Secret.password_store_sync(None, ATTR, Secret.COLLECTION_DEFAULT,
                                                      "GrazySAI Android release", value, None):
                        raise SystemExit("KDE не сохранил пароль.")
                    stored = Secret.password_lookup_sync(None, ATTR, None)
                    if not stored or not hmac.compare_digest(stored.encode(), value.encode()):
                        raise SystemExit("Не удалось прочитать пароль из KDE.")
                return value
        saved = None
    raise SystemExit("Проверьте пароль, ключ и сертификат GrazySAI.")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("version", nargs="?")
    parser.add_argument("--setup", action="store_true")
    args = parser.parse_args()
    if args.setup:
        password()
        print("KDE и сертификат GrazySAI проверены.")
        return
    version = args.version or re.search(r'^version = "([0-9.]+)"', Path("Cargo.toml").read_text(), re.M)[1]
    if not re.fullmatch(r"\d+\.\d+\.\d+", version):
        raise SystemExit("Ожидается версия X.Y.Z")
    out = Path(os.environ.get("RELEASE_DIR", "dist/release"))
    prefix = f"GrazySAI-{version}-android-arm64-"
    source = out / (prefix + "release-unsigned.apk")
    if not source.is_file() or not SIGNER.is_file():
        raise SystemExit(f"Проверьте наличие {source} и {SIGNER}")
    value = password()
    with tempfile.TemporaryDirectory(dir=out) as temp:
        apk = Path(temp) / (prefix + "signed.apk")
        subprocess.run([SIGNER, "sign", "--ks", KEY, "--ks-key-alias", ALIAS, "--ks-pass", "stdin",
                        "--key-pass", "stdin", "--v4-signing-enabled", "true", "--out", apk, source],
                       input=((value + "\n") * 2).encode(), stdout=subprocess.PIPE, check=True)
        info = subprocess.check_output([SIGNER, "verify", "--print-certs", apk], text=True)
        if re.findall(r"Signer #\d+ certificate SHA-256 digest: ([0-9a-f]+)", info) != [CERT]:
            raise SystemExit("Сертификат APK отличается от GrazySAI 1.5.1")
        digest = hashlib.sha256(apk.read_bytes()).hexdigest()
        checksum = apk.with_suffix(".apk.sha256")
        checksum.write_text(f"{digest}  {apk.name}\n")
        sidecar = apk.with_suffix(".apk.idsig")
        if not sidecar.is_file():
            raise SystemExit("Не создан файл подписи APK v4.")
        sidecar.replace(out / sidecar.name)
        apk.replace(out / apk.name)
        checksum.replace(out / checksum.name)
        print("Подпись проверена", out / apk.name)


if __name__ == "__main__":
    try:
        main()
    except GLib.Error:
        raise SystemExit("Ошибка системного хранилища. Проверьте доступ к кошельку KDE.")
