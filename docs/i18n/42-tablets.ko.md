# 그래픽 태블릿

[English](42-tablets.en.md) | [Русский](../42-tablets.md) | [Українська](42-tablets.uk.md) | [Deutsch](42-tablets.de.md) | [Français](42-tablets.fr.md) | [Español](42-tablets.es.md) | [Português](42-tablets.pt.md) | [日本語](42-tablets.ja.md) | [中文](42-tablets.zh.md) | **한국어**

GrazySAI가 펜을 얻는 방법과 드라이버가 필요한 것. 제조사 문서, Linux 커널, 사용자 토론을 근거로
정리함 (2026년 10월).

## 프로그램이 펜을 어디에서 가져오나

| 시스템 | 방법 | 제공하는 것 | 활성화 방법 |
|---|---|---|---|
| Windows | **WinTab** (`Wintab32.dll`을 드라이버가 설치) | 압력, 기울기, 회전, 펜의 뒷끝 | 「설정 → Windows: 펜을 WinTab으로」 (지금은 기본값으로 비활성: 실제 태블릿에서는 아직 확인하지 않음 — 동작하면 알려 주세요) |
| Windows | **Windows Ink** (시스템) | 압력 | 기본값; 드라이버의 「Windows Ink」 확인란 |
| Linux, X11 및 XWayland | **XInput 2** | 압력, 기울기, 회전, 펜의 뒷끝 | 할 일 없음 |
| Linux, Wayland 직접 | `zwp_tablet_v2` | — | 아직 없음: 창은 XWayland를 통해 열림 |
| FreeBSD | XInput 2 (Linux와 동일) | 압력, 기울기 | 「시스템」 토픽 참조 (43-systems.ko.md) |

Windows의 두 방법이 모두 동작하면, 패킷이 오는 동안 WinTab을 쓰고, 없으면 Windows Ink. 상태 표시줄에
압력의 원천이 표시됨: 「펜 (WinTab)」「펜 (Windows Ink)」「펜 (XInput 2)」 또는 「마우스」.

기울기와 회전은 붓 역학에 흐름: 입력 「펜 기울기」「펜이 기울어진 방향」「펜 회전」 (붓 패널 →
「역학」).

캔버스 위에서는 붓 크기 원이나 점 커서가 켜져 있을 때 시스템 화살표가 숨겨짐: 프로그램이 그리는
포인터는 태블릿을 통해 XInput 2로 작업할 때도 계속 보임.

## 브랜드와 드라이버

| 브랜드 | 제품군 | Windows: WinTab / Ink | Linux |
|---|---|---|---|
| Wacom | One, Intuos, Intuos Pro, Cintiq, Cintiq Pro, Movink | 둘 다 (WinTab은 Wacom 고유) | 커널 드라이버 `wacom`과 `xf86-input-wacom` / libinput |
| XP-Pen | Deco, Deco Pro, Artist, Artist Pro, Innovator | 둘 다; Ink는 드라이버의 확인란 | 커널의 `hid-uclogic` (UGEE v2, Artist 24 Pro는 6.19부터) 및 XP-Pen 자체 드라이버 |
| Huion | Inspiroy, Kamvas, Kamvas Pro | 둘 다; Huion은 드라이버 모드를 프로그램에 맞추라고 권함 | `hid-uclogic` / DIGImend 및 Huion 자체 드라이버 |
| Gaomon | S, M, PD | 둘 다 | `hid-uclogic` (많은 모델이 Huion과 같은 컨트롤러) |
| UGEE | M, S, U, Ugee 2150 | 둘 다 | `hid-uclogic` (Linux 5.1 이상) |
| Veikk | A, VK, Studio | 둘 다 | Veikk 자체 드라이버; 커널에는 부분적으로 |
| Xencelabs | Pen Tablet, Pen Display | 둘 다 | Xencelabs 자체 드라이버 |
| Parblo, Artisul, Simbans, BOSTO | 여러 가지 | 보통 둘 다 | 대부분의 경우 `hid-uclogic` 또는 일반 HID |

Windows용 조언: 압력이 없으면 드라이버에서 「Windows Ink」를 전환 (켜기/끄기) 하고 드라이버와
GrazySAI를 다시 시작; GrazySAI에서는 설정에서 WinTab을 끌 수 있음.

## 드라이버가 무엇을 설치하나 (드라이버 자체로 확인, 2026년 10월)

공식 Linux 드라이버를 내려받아 분석함: XP-Pen 4.0.15, Huion 15.0.0.162, UGEE 4.3.4, Veikk 3.5.10,
Xencelabs 1.3.0 (Gaomon 16.0.0.49 링크는 파일을 반환하지 않음). 모두 스스로 태블릿을 읽고
`/dev/uinput`를 통해 가상 펜을 만듦; X11에서 그 축은 「Abs Pressure」「Abs Tilt X」「Abs Tilt Y」라
불림 — 바로 GrazySAI가 읽는 것. 즉, 제조사 드라이버가 있든 없든 (커널 드라이버 `wacom` /
`hid-uclogic`) 압력과 기울기는 동일하게 옴.

Windows: XP-Pen 4.0.19 드라이버를 테스트 PC에 설치 — `Wintab32.dll`를 둠; WinTab을 켠 GrazySAI는 이를
로드하고, 태블릿이 연결되지 않으면 「WinTab은 있지만 태블릿을 찾지 못함 — Windows Ink」라고 씀.

실행하지 않고 푼 Windows 드라이버: Wacom 6.4.12-3, Gaomon 16.0.0.194, XP-Pen 4.0.19. Wacom과
Gaomon에서 `Wintab32.dll` (x86과 x64; Wacom은 ARM64도)가 GrazySAI가 호출하는 모든 함수를 반환하며,
`WTInfoW`와 `WTOpenW`도 포함; XP-Pen 4.0.19 설치 프로그램에서는 라이브러리가 더 깊게 포장되어 테스트
PC에서만 읽음. Gaomon 드라이버는 `WintabMapMode.ini`에 프로그램 목록을 둠 (SAI와 SAI2는 있고 GrazySAI는
없음 — 기본 모드 동작). 기울기 단위는 드라이버가 정하므로, GrazySAI는 이제 10분의 1도로 가정하지 않고
`DVC_ORIENTATION`에서 가져옴; 펜의 뒷끝은 `TPS_INVERT`로도 판정됨. Windows 실제 태블릿에서는 이를
확인하지 않음. Huion의 Windows 드라이버는 내려받지 않음: 페이지가 직접 링크를 반환하지 않음.

Wacom: X11 드라이버 `xf86-input-wacom` 1.2.3 (소스로 확인)은 축을 동일하게 라벨 매김 — 「Abs
Pressure」「Abs Tilt X/Y」, 그리고 Art Pen의 회전과 휠은 「Abs Rotation Z」「Abs Wheel」, 이를
GrazySAI도 읽음. Wacom, Huion, Gaomon의 Windows 드라이버는 모델 선택 페이지에서만 내려받고 직접 링크가
없으므로 분석하지 않음.

## 확인된 모델

| 모델 | 시스템 | 방법 | 무엇을 확인했나 |
|---|---|---|---|
| XP-Pen Artist 24 Pro | Linux (X11, XWayland) | XInput 2 | 압력, 펜의 뒷끝 |
| 가상 펜 (`PAINT_VIRTUAL_PEN`) | Linux, Windows (Wine) | Windows Ink | 압력, 터치, 지우개 |
| — | Wine 위 Windows, 태블릿 없음 | WinTab | 시작함; 태블릿이 없으면 Windows Ink 유지; WinTab은 실제 태블릿으로 아직 미확인 |

다른 모델은 후기에 근거: [Issues](https://github.com/grazyping/GrazySAI/issues)에 어떤 모델이고 상태
표시줄에 무엇이 보이는지 써 주세요.

## 출처

- Huion: [앱에서 압력이 동작하지 않음](https://support.huion.com/en/support/solutions/articles/44002618549), [V15 드라이버 설정](https://support.huion.com/en/support/solutions/articles/44002356041)
- Krita: [WinTab과 Windows Ink](https://krita-artists.org/t/difference-between-wintab-and-windows-ink-input/12781)
- Linux 커널: [6.19의 XP-Pen Artist 24 Pro](https://www.phoronix.com/news/Linux-6.19-XP-PEN-Artist-24-Pro), [5.1의 UC-Logic 추가](https://www.phoronix.com/news/Linux-5.1-UC-Logic-Additions), [XP-Pen Deco L](https://www.phoronix.com/news/Linux-5.20-XP-PEN-Deco-L), [DIGImend](https://github.com/DIGImend/digimend-kernel-drivers/releases)