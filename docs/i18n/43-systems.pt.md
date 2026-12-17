# Sistemas

[English](43-systems.en.md) | [Русский](../43-systems.md) | [Українська](43-systems.uk.md) | [Deutsch](43-systems.de.md) | [Français](43-systems.fr.md) | [Español](43-systems.es.md) | **Português** | [日本語](43-systems.ja.md) | [中文](43-systems.zh.md) | [한국어](43-systems.ko.md)

Onde o GrazySAI funciona, como é compilado e o que foi verificado (outubro de 2026).

## Android 10+ (ARM64) · 1.5.1

[`GrazySAI-1.5.1-android-arm64-signed.apk`](https://github.com/grazyping/GrazySAI/releases/download/v1.5.1/GrazySAI-1.5.1-android-arm64-signed.apk)

Abra o arquivo no dispositivo e confirme a instalação. Use o seletor de arquivos do sistema para abrir e salvar desenhos.

Toque com dois dedos para desfazer ou com três para refazer. Mantenha a tela de desenho pressionada para abrir a paleta rápida. Se usar uma caneta, você pode desativar o desenho com o dedo nas configurações.

## Resumo

| Sistema | Build | Verificado |
|---|---|---|
| Linux x86_64 (X11, Wayland via XWayland) | main, `cargo build --release` | máquina do desenvolvedor (KDE Plasma), tela Xvfb oculta |
| Windows 10 e 11 x86_64 | main, alvo `x86_64-pc-windows-gnullvm` | Windows 11 real, Wine |
| Windows 7, 8, 8.1 x86_64 | separado, `tools/build-win7.sh` | Wine no modo Windows 7 (não em um Windows 7 real) |
| FreeBSD 15 x86_64 | separado, `tools/build-freebsd.sh` (no Linux) | máquina virtual FreeBSD 15.1, Xvfb: janela, menus, um traço |
| Windows Vista e XP | nenhuma | veja «Windows XP e Vista» |

## Linux: desktops e gerenciadores de janelas

O programa é uma janela X11 comum (em uma sessão Wayland — via XWayland: só assim a
caneta vem com pressão). Janelas separadas (visualizações flutuantes, biblioteca de pincéis, painéis) são janelas do sistema.

Verificado em uma tela oculta (`tools/wm-check.sh`: janela, menu, teclas): Openbox (base do LXDE e
LXQt), Fluxbox, IceWM, i3, bspwm, Metacity (GNOME Flashback). KDE Plasma é a máquina do desenvolvedor
(X11 e Wayland). GNOME (Mutter), Xfce (xfwm4), Cinnamon (Muffin), MATE (Marco), awesome,
Sway e Hyprland não puderam ser iniciados sem uma sessão completa — comentários são bem-vindos; nos
compositores Wayland o programa roda via XWayland.

## FreeBSD

Compilado no Linux: alvo `x86_64-unknown-freebsd`, clang e lld do llvm-mingw, o
`base.txz` do FreeBSD 15.1 como sysroot. A caneta vem via XInput 2, como no Linux (o cfg `xdg` no
`build.rs`: Linux e FreeBSD são desktops freedesktop). Pacotes necessários: `xorg` (ou
`xorg-vfbserver` para as verificações), `mesa-dri`, `mesa-libs`, `libxkbcommon`.

Instalação: o pacote do release — `pkg add grazysai-VERSION.pkg` (`pkg` traz o Mesa e as
bibliotecas X11 sozinho), ou o arquivo `freebsd-x86_64.tar.gz`. O pacote é compilado por
`tools/freebsd/mkpkg.sh` (`pkg create` em uma máquina virtual FreeBSD).

## Windows 7, 8 e 8.1

A biblioteca padrão do Rust exige Windows 10 desde a 1.78. Para Windows 7 — o
alvo `x86_64-win7-windows-gnu` (tier 3): Rust nightly e `-Zbuild-std`. Além disso:

- na tabela de importação, `combase.dll` torna-se `ole32.dll` (onde `CoTaskMemFree` vive no Windows
  7), e `PathCchStripPrefix` (ausente antes do Windows 8, usado pela área de transferência) vem de um minúsculo
  `gspathcch.dll` colocado ao lado do programa;
- o Universal C Runtime é necessário (atualização KB2999226; normalmente presente em um Windows 7
  SP1 atualizado) e um driver gráfico com OpenGL 2.0 ou mais novo.

O atualizador embutido («Ajuda → Verificar atualizações») usa o `curl` e o `tar` do sistema: Windows 7/8
e FreeBSD não os têm por padrão — baixe o arquivo do release manualmente lá.

## Windows XP e Vista

Teoria, sem build:

- o Rust não suporta XP oficialmente; existe o projeto rust9x (Rust 1.76 e
  alvos `*-rust9x-windows-*`), mas o GrazySAI usa recursos de linguagem mais novos que 1.76, e o rust9x
  em si é «instável».
- a camada de janela e OpenGL (winit, glutin) aponta para Windows 7+: precisa das APIs do Windows 7 (touch
  input, DPI, DWM). No XP seria preciso substituir a camada de janela e fazer o desenho por software.
- drivers de XP com OpenGL 2.0+ são raros; placas antigas têm apenas OpenGL 1.1 (o renderizador por software do Windows).
- Vista: o alvo `win7` usa as APIs do Windows 7 em alguns lugares; rodar no Vista não está verificado nem prometido.

Conclusão: XP e Vista exigiriam um programa leve separado (32 bits, renderização por software, sua própria
janela Win32) — um projeto separado, não um build do GrazySAI.

## Fontes

- Rust: [rust9x](https://github.com/rust9x/rust/wiki), [estado do XP](https://github.com/rust-lang/compiler-team/issues/378), [discussão](https://internals.rust-lang.org/t/is-there-a-timeline-for-officially-ending-xp-support/11109)
- FreeBSD: [imagens de VM e base.txz](https://download.freebsd.org/releases/)