# Графічні планшети

[English](42-tablets.en.md) | [Русский](../42-tablets.md) | **Українська** | [Deutsch](42-tablets.de.md) | [Français](42-tablets.fr.md) | [Español](42-tablets.es.md) | [Português](42-tablets.pt.md) | [日本語](42-tablets.ja.md) | [中文](42-tablets.zh.md) | [한국어](42-tablets.ko.md)

Як GrazySAI отримує перо і що потрібно від драйвера. Зведено за документацією виробників,
ядра Linux та обговореннями користувачів (жовтень 2026).

## Звідки програма бере перо

| Система | Спосіб | Що дає | Як увімкнути |
|---|---|---|---|
| Windows | **WinTab** (`Wintab32.dll` ставить драйвер) | натиск, нахил, поворот, зворотний кінець пера | «Налаштування → Windows: перо через WinTab» (поки вимкнено за замовчуванням: на справжньому планшеті ще не перевірено — напишіть, чи працює у вас) |
| Windows | **Windows Ink** (система) | натиск | за замовчуванням; у драйвері — прапорець «Windows Ink» |
| Linux, X11 і XWayland | **XInput 2** | натиск, нахил, поворот, зворотний кінець пера | нічого не потрібно |
| Linux, Wayland напряму | `zwp_tablet_v2` | — | поки немає: вікно відкривається через XWayland |
| FreeBSD | XInput 2 (як Linux) | натиск, нахил | див. тему «Системи» (43-systems.uk.md) |

Якщо працюють обидва способи Windows, береться WinTab, доки від нього йдуть пакети; без них — Windows Ink.
У рядку стану видно, звідки зараз натиск: «перо (WinTab)», «перо (Windows Ink)», «перо
(XInput 2)» або «миша».

Нахил і поворот ідуть в динаміку пензля: входи «Нахил пера», «Куди нахилене перо», «Поворот
пера» (панель пензля → «Динаміка»).

Над полотном системна стрілка приховується, коли увімкнено коло розміру пензля або курсор-точку:
намальований програмою вказівник залишається видимим і при роботі з планшетом через XInput 2.

## Бренди та драйвери

| Бренд | Лінійки | Windows: WinTab / Ink | Linux |
|---|---|---|---|
| Wacom | One, Intuos, Intuos Pro, Cintiq, Cintiq Pro, Movink | обидва (WinTab — рідний для Wacom) | драйвер `wacom` в ядрі та `xf86-input-wacom` / libinput |
| XP-Pen | Deco, Deco Pro, Artist, Artist Pro, Innovator | обидва; Ink — прапорець у драйвері | `hid-uclogic` в ядрі (моделі UGEE v2, Artist 24 Pro — з 6.19) та свій драйвер XP-Pen |
| Huion | Inspiroy, Kamvas, Kamvas Pro | обидва; Huion радить, щоб режим драйвера збігався з режимом програми | `hid-uclogic` / DIGImend і свій драйвер Huion |
| Gaomon | S, M, PD | обидва | `hid-uclogic` (багато моделей — ті самі контролери, що в Huion) |
| UGEE | M, S, U, Ugee 2150 | обидва | `hid-uclogic` (з Linux 5.1 і новіше) |
| Veikk | A, VK, Studio | обидва | свій драйвер Veikk; в ядрі — частково |
| Xencelabs | Pen Tablet, Pen Display | обидва | свій драйвер Xencelabs |
| Parblo, Artisul, Simbans, BOSTO | різні | зазвичай обидва | найчастіше `hid-uclogic` або загальний HID |

Порада для Windows: якщо немає натиску — переключити в драйвері «Windows Ink» (увім/вимик) і
перезапустити драйвер і GrazySAI; у GrazySAI можна вимкнути WinTab у налаштуваннях.

## Що ставлять драйвери (перевірено за самими драйверами, жовтень 2026)

Завантажено та розібрано офіційні драйвери Linux: XP-Pen 4.0.15, Huion 15.0.0.162, UGEE 4.3.4,
Veikk 3.5.10, Xencelabs 1.3.0 (Gaomon 16.0.0.49 — посилання не віддало файл). Усі вони читають планшет
самі та створюють віртуальне перо через `/dev/uinput`; у X11 його осі називаються «Abs Pressure»,
«Abs Tilt X», «Abs Tilt Y» — саме ті, що читає GrazySAI. Отже, з фірмовим драйвером і без
нього (драйвер ядра `wacom` / `hid-uclogic`) натиск і нахил приходять однаково.

Windows: драйвер XP-Pen 4.0.19 поставлено на тестовий ПК — він кладе `Wintab32.dll`; GrazySAI
з увімкненим WinTab завантажує її і без підключеного планшета пише «WinTab є, але планшет не
знайдено — Windows Ink».

Розпаковано без запуску драйвери для Windows: Wacom 6.4.12-3, Gaomon 16.0.0.194, XP-Pen 4.0.19. У Wacom
та Gaomon `Wintab32.dll` (x86 і x64; у Wacom ще ARM64) віддає всі функції, які викликає GrazySAI, включаючи
`WTInfoW` і `WTOpenW`; в інсталяторі XP-Pen 4.0.19 бібліотека упакована глибше і прочитана лише на
тестовому ПК. Драйвер Gaomon тримає список програм у `WintabMapMode.ini` (там є SAI і SAI2, GrazySAI
немає — працює режим за замовчуванням). Одиниці нахилу задає драйвер, тому GrazySAI тепер бере їх з
`DVC_ORIENTATION`, а не вважає їх десятигами градуса; зворотний кінець пера визначається ще й за `TPS_INVERT`.
Із справжнім планшетом під Windows це не перевірено. Драйвер Huion для Windows не завантажено: сторінка не
віддає прямих посилань.

Wacom: драйвер X11 `xf86-input-wacom` 1.2.3 (перевірено за вихідним кодом) підписує осі так само — «Abs Pressure», «Abs Tilt X/Y», а поворот Art Pen і коліщатко — «Abs Rotation Z» і «Abs Wheel», їх GrazySAI теж читає. Драйвери Windows Wacom, Huion і Gaomon завантажуються лише зі сторінок вибору моделі; прямих посилань немає, тому не розібрані.

## Перевірені моделі

| Модель | Система | Спосіб | Що перевірено |
|---|---|---|---|
| XP-Pen Artist 24 Pro | Linux (X11, XWayland) | XInput 2 | натиск, зворотний кінець пера |
| Віртуальне перо (`PAINT_VIRTUAL_PEN`) | Linux, Windows (Wine) | Windows Ink | натиск, дотики, ластик |
| — | Windows під Wine, без планшета | WinTab | програма запускається, без планшета залишається на Windows Ink; із справжнім планшетом WinTab ще не перевірено |

Інші моделі — за відгуками: пишіть в [Issues](https://github.com/grazyping/GrazySAI/issues),
яка модель і що в рядку стану.

## Джерела

- Huion: [натиск не працює в програмі](https://support.huion.com/en/support/solutions/articles/44002618549), [налаштування драйвера V15](https://support.huion.com/en/support/solutions/articles/44002356041)
- Krita: [WinTab і Windows Ink](https://krita-artists.org/t/difference-between-wintab-and-windows-ink-input/12781)
- Ядро Linux: [XP-Pen Artist 24 Pro в 6.19](https://www.phoronix.com/news/Linux-6.19-XP-PEN-Artist-24-Pro), [нові планшети UC-Logic в 5.1](https://www.phoronix.com/news/Linux-5.1-UC-Logic-Additions), [XP-Pen Deco L](https://www.phoronix.com/news/Linux-5.20-XP-PEN-Deco-L), [DIGImend](https://github.com/DIGImend/digimend-kernel-drivers/releases)