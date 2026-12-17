# 시스템

[English](43-systems.en.md) | [Русский](../43-systems.md) | [Українська](43-systems.uk.md) | [Deutsch](43-systems.de.md) | [Français](43-systems.fr.md) | [Español](43-systems.es.md) | [Português](43-systems.pt.md) | [日本語](43-systems.ja.md) | [中文](43-systems.zh.md) | **한국어**

GrazySAI가 어디서 동작하는지, 어떻게 빌드되는지, 무엇이 확인되었는지(2026년 10월).

## Android 10+ (ARM64) · 1.5.1

[`GrazySAI-1.5.1-android-arm64-signed.apk`](https://github.com/grazyping/GrazySAI/releases/download/v1.5.1/GrazySAI-1.5.1-android-arm64-signed.apk)

기기에서 파일을 열고 설치를 승인하세요. 그림을 열고 저장할 때는 시스템 파일 선택기를 사용하세요.

두 손가락으로 탭하면 실행을 취소하고 세 손가락으로 탭하면 다시 실행합니다. 캔버스를 길게 누르면 빠른 팔레트가 열립니다. 펜을 쓸 때는 설정에서 손가락 그리기를 끌 수 있습니다.

## 요약

| 시스템 | 빌드 | 확인됨 |
|---|---|---|
| Linux x86_64(X11, Wayland는 XWayland 경유) | main, `cargo build --release` | 개발자 컴퓨터(KDE Plasma), 숨겨진 Xvfb 디스플레이 |
| Windows 10 및 11 x86_64 | main, 대상 `x86_64-pc-windows-gnullvm` | 실제 Windows 11, Wine |
| Windows 7, 8, 8.1 x86_64 | 별도, `tools/build-win7.sh` | Wine의 Windows 7 모드(실제 Windows 7 위가 아님) |
| FreeBSD 15 x86_64 | 별도, `tools/build-freebsd.sh`(Linux 위) | FreeBSD 15.1 가상 머신, Xvfb: 창, 메뉴, 한 개의 선 |
| Windows Vista 및 XP | 없음 | 「Windows XP 및 Vista」 참조 |

## Linux: 데스크톱 및 창 관리자

이 프로그램은 평범한 X11 창이다(Wayland 세션에서는 XWayland 경유: 이렇게 해야만
펜이 압력을 받는다). 별도 창(플로팅 뷰, 브러시 라이브러리, 패널)은 시스템 창이다.

숨겨진 디스플레이에서 확인(`tools/wm-check.sh`: 창, 메뉴, 키): Openbox(LXDE 및
LXQt의 기반), Fluxbox, IceWM, i3, bspwm, Metacity(GNOME Flashback). KDE Plasma는 개발자의
컴퓨터이다(X11 및 Wayland). GNOME(Mutter), Xfce(xfwm4), Cinnamon(Muffin), MATE(Marco), awesome,
Sway 및 Hyprland는 완전한 세션 없이 시작할 수 없었다 — 피드백 환영; Wayland
컴포지터에서는 프로그램이 XWayland 경유로 동작한다.

## FreeBSD

Linux 위에서 빌드: 대상 `x86_64-unknown-freebsd`, llvm-mingw의 clang 및 lld, sysroot로서의
FreeBSD 15.1 `base.txz`. 펜은 XInput 2 경유, Linux와 마찬가지로(`build.rs`의 `xdg` cfg:
Linux와 FreeBSD는 freedesktop 데스크톱이다). 필요한 패키지: `xorg`(또는 확인용
`xorg-vfbserver`), `mesa-dri`, `mesa-libs`, `libxkbcommon`.

설치: 릴리스의 패키지 — `pkg add grazysai-VERSION.pkg`(`pkg`가 Mesa 및
X11 라이브러리를 스스로 끌어옴), 또는 `freebsd-x86_64.tar.gz` 아카이브. 패키지는
`tools/freebsd/mkpkg.sh`가 빌드한다(FreeBSD 가상 머신에서의 `pkg create`).

## Windows 7, 8 및 8.1

Rust 표준 라이브러리는 1.78부터 Windows 10을 요구한다. Windows 7에는 —
대상 `x86_64-win7-windows-gnu`(tier 3): nightly Rust 및 `-Zbuild-std`. 게다가:

- 임포트 테이블에서 `combase.dll`이 `ole32.dll`이 된다(`CoTaskMemFree`가 Windows
  7에서 사는 곳), 그리고 `PathCchStripPrefix`(Windows 8 이전에는 없고 클립보드가 사용하는)는 프로그램 옆에 둔 아주 작은
  `gspathcch.dll`에서 온다;
- Universal C Runtime이 필요하다(업데이트 KB2999226; 일반적으로 업데이트된 Windows 7
  SP1에 있음) 그리고 OpenGL 2.0 이상인 그래픽 드라이버.

내장 업데이트 프로그램(「도움말 → 업데이트 확인」)은 시스템의 `curl` 및 `tar`를 사용한다: Windows 7/8
및 FreeBSD는 기본적으로 빠져 있다 — 거기서는 릴리스 아카이브를 수동으로 다운로드한다.

## Windows XP 및 Vista

이론, 빌드 없음:

- Rust는 XP를 공식 지원하지 않는다; rust9x 프로젝트(Rust 1.76 및
  `*-rust9x-windows-*` 대상)가 있지만, GrazySAI는 1.76보다 더 새로운 언어 기능을 사용하며, rust9x 자체는 「불안정」이다.
- 창 및 OpenGL 계층(winit, glutin)은 Windows 7+를 겨냥한다: Windows 7 API가 필요하다(터치
  입력, DPI, DWM). XP에서는 창 계층을 교체하고 소프트웨어로 그려야 한다.
- OpenGL 2.0+가 있는 XP 드라이버는 드물다; 오래된 카드는 OpenGL 1.1만 있다(Windows 소프트웨어 렌더러).
- Vista: `win7` 대상은 일부 곳에서 Windows 7 API를 사용한다; Vista에서의 실행은 확인되지도 보장되지도 않았다.

결론: XP와 Vista에는 별도의 가벼운 프로그램이 필요하다(32비트, 소프트웨어 렌더링, 자체 Win32
창) — 별도의 프로젝트지, GrazySAI 빌드가 아니다.

## 출처

- Rust: [rust9x](https://github.com/rust9x/rust/wiki), [XP 상태](https://github.com/rust-lang/compiler-team/issues/378), [논의](https://internals.rust-lang.org/t/is-there-a-timeline-for-officially-ending-xp-support/11109)
- FreeBSD: [VM 이미지 및 base.txz](https://download.freebsd.org/releases/)