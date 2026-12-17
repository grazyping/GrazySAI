# Системи

[English](43-systems.en.md) | [Русский](../43-systems.md) | **Українська** | [Deutsch](43-systems.de.md) | [Français](43-systems.fr.md) | [Español](43-systems.es.md) | [Português](43-systems.pt.md) | [日本語](43-systems.ja.md) | [中文](43-systems.zh.md) | [한국어](43-systems.ko.md)

Де GrazySAI працює, як збирається та що перевірено (жовтень 2026).

## Android 10+ (ARM64) · 1.5.1

[`GrazySAI-1.5.1-android-arm64-signed.apk`](https://github.com/grazyping/GrazySAI/releases/download/v1.5.1/GrazySAI-1.5.1-android-arm64-signed.apk)

Відкрийте файл на пристрої та підтвердьте встановлення. Відкривайте й зберігайте малюнки через системне вікно вибору файлів.

Торкніться полотна двома пальцями, щоб скасувати дію, або трьома, щоб повторити. Тривалий дотик відкриває швидку палітру. У налаштуваннях можна вимкнути малювання пальцем під час роботи пером.

## Зведення

| Система | Збірка | Перевірено |
|---|---|---|
| Linux x86_64 (X11, Wayland через XWayland) | main, `cargo build --release` | машина розробника (KDE Plasma), прихований екран Xvfb |
| Windows 10 і 11 x86_64 | main, ціль `x86_64-pc-windows-gnullvm` | справжній Windows 11, Wine |
| Windows 7, 8, 8.1 x86_64 | окрема, `tools/build-win7.sh` | Wine в режимі Windows 7 (не на справжньому Windows 7) |
| FreeBSD 15 x86_64 | окрема, `tools/build-freebsd.sh` (на Linux) | віртуальна машина FreeBSD 15.1, Xvfb: вікно, меню, штрих |
| Windows Vista і XP | немає | див. «Windows XP і Vista» |

## Linux: стільниці та менеджери вікон

Програма — звичайне вікно X11 (у сеансі Wayland — через XWayland: лише так перо
дає тиск). Окремі вікна (плаваючі перегляди, бібліотека пензлів, панелі) — системні вікна.

Перевірено на прихованому екрані (`tools/wm-check.sh`: вікно, меню, клавіші): Openbox (основа LXDE і
LXQt), Fluxbox, IceWM, i3, bspwm, Metacity (GNOME Flashback). KDE Plasma — машина розробника
(X11 і Wayland). GNOME (Mutter), Xfce (xfwm4), Cinnamon (Muffin), MATE (Marco), awesome,
Sway і Hyprland не вдалося запустити без повного сеансу — відгуки вітаються; на композиторах
Wayland програма працює через XWayland.

## FreeBSD

Збирається на Linux: ціль `x86_64-unknown-freebsd`, clang і lld з llvm-mingw, FreeBSD 15.1
`base.txz` як sysroot. Перо працює через XInput 2, як на Linux (cfg `xdg` у `build.rs`:
Linux і FreeBSD — стільниці freedesktop). Пакети: `xorg` (або `xorg-vfbserver` для
перевірок), `mesa-dri`, `mesa-libs`, `libxkbcommon`.

Встановлення: пакет з релізу — `pkg add grazysai-VERSION.pkg` (`pkg` сам підтягує Mesa і
бібліотеки X11), або архів `freebsd-x86_64.tar.gz`. Пакет будує
`tools/freebsd/mkpkg.sh` (`pkg create` у віртуальній машині FreeBSD).

## Windows 7, 8 і 8.1

Стандартна бібліотека Rust починаючи з 1.78 вимагає Windows 10. Для Windows 7 —
ціль `x86_64-win7-windows-gnu` (tier 3): nightly Rust і `-Zbuild-std`. Крім того:

- у таблиці імпорту `combase.dll` стає `ole32.dll` (де `CoTaskMemFree` живий на Windows
  7), а `PathCchStripPrefix` (відсутній до Windows 8, використовується буфером обміну) береться з крихітного
  `gspathcch.dll`, покладеного поруч із програмою;
- потрібен Universal C Runtime (оновлення KB2999226; зазвичай присутній на оновленому Windows 7
  SP1) і графічний драйвер з OpenGL 2.0 або новішим.

Вбудований оновлювач («Довідка → Перевірити оновлення») використовує системні `curl` і `tar`: на
Windows 7/8 і FreeBSD їх немає за замовчуванням — там завантажте архів релізу вручну.

## Windows XP і Vista

Теорія, без збірки:

- Rust офіційно не підтримує XP; є проєкт rust9x (Rust 1.76 і
  цілі `*-rust9x-windows-*`), але GrazySAI використовує мовні можливості новіші за 1.76, а rust9x
  сам по собі — «нестабільний».
- Шар вікон та OpenGL (winit, glutin) орієнтований на Windows 7+: потрібні API Windows 7 (touch
  input, DPI, DWM). На XP довелося б замінити шар вікон і малювати програмно.
- Драйвери XP з OpenGL 2.0+ рідкісні; на старих картах лише OpenGL 1.1 (програмний рендерер Windows).
- Vista: ціль `win7` місцями використовує API Windows 7; запуск на Vista не перевірено і не обіцяно.

Висновок: для XP і Vista потрібна окрема легка програма (32-бітна, програмний рендеринг, власне
вікно Win32) — окремий проєкт, а не збірка GrazySAI.

## Джерела

- Rust: [rust9x](https://github.com/rust9x/rust/wiki), [стан XP](https://github.com/rust-lang/compiler-team/issues/378), [обговорення](https://internals.rust-lang.org/t/is-there-a-timeline-for-officially-ending-xp-support/11109)
- FreeBSD: [образи VM і base.txz](https://download.freebsd.org/releases/)