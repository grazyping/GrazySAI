#!/usr/bin/env bash
#
# sign-release-apk.sh — интерактивная подписание release APK GrazySAI.
#
# Что делает:
#   1. Создаёт release keystore (если ещё нет) — с правильным country code (RU).
#   2. Подписывает unsigned release APK твоим keystore.
#   3. Проверяет подпись + показывает сертификат.
#
# Запуск:
#   cd /mnt/MUSORNOE/GrazySAI
#   ./sign-release-apk.sh [ВЕРСИЯ]
# Без аргумента берётся самый свежий unsigned APK в dist/release (STALE/BROKEN игнорируются).
#
# Пароль keystore вводится интерактивно (не эхоится, не попадает в history).
# Если keystore уже существует — скрипт спросит, пересоздавать ли.
#

# Если запустили через sh/dash (не bash) — перезапускаемся через bash:
# read -s, [[ =~ ]] и pipefail — bash-специфичны, dash их не понимает.
if [ -z "${BASH_VERSION:-}" ]; then
  exec bash "$0" "$@"
fi

set -euo pipefail

# ============================================================================
# Пути (настраиваемо)
# ============================================================================
PROJECT_DIR="/mnt/MUSORNOE/GrazySAI/paint-rs"
KEYSTORE="${HOME}/grazysai-release.jks"
KEY_ALIAS="grazysai"
# Версия: аргумент $1, иначе самый свежий unsigned APK (glob не ловит STALE/BROKEN)
RELEASE_DIR="${PROJECT_DIR}/dist/release"
VERSION="${1:-}"
if [ -z "$VERSION" ]; then
    VERSION=$(ls "$RELEASE_DIR"/GrazySAI-*-android-arm64-release-unsigned.apk 2>/dev/null \
        | sed -E 's|.*/GrazySAI-([0-9.]+)-android.*|\1|' \
        | sort -V | tail -1)
fi
[ -n "$VERSION" ] || { echo "ОШИБКА: не нашёл unsigned APK в $RELEASE_DIR (запусти: $0 1.5.1)"; exit 1; }
UNSIGNED_APK="${RELEASE_DIR}/GrazySAI-${VERSION}-android-arm64-release-unsigned.apk"
SIGNED_APK="${RELEASE_DIR}/GrazySAI-${VERSION}-android-arm64-signed.apk"

# Android SDK (apksigner + keytool из JDK)
ANDROID_SDK="${HOME}/.local/android-sdk"
APKSIGNER="${ANDROID_SDK}/build-tools/36.1.0/apksigner"
KEYTOOL="${JAVA_HOME:-/home/grazyping/.local/opt/jdk-21}/bin/keytool"
# fallback: если JAVA_HOME не задан, ищем keytool в PATH
if [ ! -x "$KEYTOOL" ]; then
  KEYTOOL="$(command -v keytool 2>/dev/null || true)"
fi

# ============================================================================
# Вспомогалки
# ============================================================================
err()  { printf '\033[31mОШИБКА:\033[0m %s\n' "$*" >&2; exit 1; }
info() { printf '\033[36m==>\033[0m %s\n' "$*"; }
ok()   { printf '\033[32m✓\033[0m %s\n' "$*"; }
ask()  { printf '\033[33m? %s\033[0m ' "$*"; }

# ============================================================================
# 0. Проверки окружения
# ============================================================================
info "Проверяю окружение..."

[ -x "$APKSIGNER" ] || err "apksigner не найден: $APKSIGNER (проверь Android SDK)"
[ -n "$KEYTOOL" ] && [ -x "$KEYTOOL" ] || err "keytool не найден (задай JAVA_HOME или установи JDK)"
[ -f "$UNSIGNED_APK" ] || err "unsigned APK не найден: $UNSIGNED_APK"

ok "apksigner: $APKSIGNER"
ok "keytool:   $KEYTOOL"
ok "APK:       $UNSIGNED_APK ($(du -h "$UNSIGNED_APK" | cut -f1))"

# ============================================================================
# 1. Keystore: создать или использовать существующий
# ============================================================================
echo ""
if [ -f "$KEYSTORE" ]; then
    ok "Keystore уже существует: $KEYSTORE"
    ask "Пересоздать? (y/N, старый будет переименован в .bak): "
    read -r RECREATE
    if [[ ! "$RECREATE" =~ ^[Yy] ]]; then
        info "Использую существующий keystore."
        SKIP_CREATE=1
    else
        BACKUP="${KEYSTORE}.bak.$(date +%Y%m%d-%H%M%S)"
        mv "$KEYSTORE" "$BACKUP"
        ok "Старый keystore переименован в: $BACKUP"
        SKIP_CREATE=0
    fi
else
    SKIP_CREATE=0
fi

# ============================================================================
# 2. Создание keystore (интерактивно, пароль не эхоится)
# ============================================================================
if [ "$SKIP_CREATE" -eq 0 ]; then
    echo ""
    info "Создаю release keystore: $KEYSTORE"
    echo "    Заполни данные сертификата. Country code — две буквы (RU для России),"
    echo "    НЕ почтовый индекс. organizational unit можно пропустить (точкой)."
    echo ""

    # Пароль: вводим дважды, не эхоится, не попадает в history/процессы
    ask "Введи пароль keystore (не эхоится): "
    read -rs KS_PASS
    echo ""
    ask "Повтори пароль: "
    read -rs KS_PASS2
    echo ""

    [ -n "$KS_PASS" ] || err "Пароль пустой — keystore без пароля создать нельзя"
    [ "$KS_PASS" = "$KS_PASS2" ] || err "Пароли не совпадают"

    # keytool: -dname не используем — пусть спросит DN интерактивно (чтобы ты сам ввёл
    # страну и не попался на индекс). Пароль передаём через переменную окружения,
    # НЕ через аргумент командной строки (иначе светится в ps/history).
    export KS_PASS
    "$KEYTOOL" -genkeypair -v \
        -keystore "$KEYSTORE" \
        -alias "$KEY_ALIAS" \
        -keyalg RSA -keysize 2048 -validity 10000 \
        -storepass:env KS_PASS \
        -keypass:env KS_PASS

    unset KS_PASS2          # KS_PASS оставлен для подписи (секция 3)
    ok "Keystore создан: $KEYSTORE"
fi

# ============================================================================
# 3. Подпись APK
# ============================================================================
echo ""
info "Подписываю APK..."

# Пароль для apksigner: запрашиваем, только если ещё не задан (если keystore
# существовал раньше и мы его не пересоздавали — тогда KS_PASS пуст).
if [ -z "${KS_PASS:-}" ]; then
    ask "Введи пароль keystore (не эхоится): "
    read -rs KS_PASS
    echo ""
    [ -n "$KS_PASS" ] || err "Пароль пустой"
fi
export KS_PASS

"$APKSIGNER" sign \
    --ks "$KEYSTORE" \
    --ks-key-alias "$KEY_ALIAS" \
    --ks-pass env:KS_PASS \
    --out "$SIGNED_APK" \
    "$UNSIGNED_APK"

unset KS_PASS 2>/dev/null || true
ok "APK подписан: $SIGNED_APK ($(du -h "$SIGNED_APK" | cut -f1))"

# ============================================================================
# 4. Проверка подписи + сертификат
# ============================================================================
echo ""
info "Проверяю подпись..."
"$APKSIGNER" verify --print-certs "$SIGNED_APK" | head -20
echo ""
ok "ПОДПИСЬ ВАЛИДНА — APK готов к установке на устройство (arm64-v8a)."
echo ""
info "Установка: adb install -r $SIGNED_APK"
info "Или скопируй APK на телефон и запусти (разреши 'неизвестные источники')."