# Systèmes

[English](43-systems.en.md) | [Русский](../43-systems.md) | [Українська](43-systems.uk.md) | [Deutsch](43-systems.de.md) | **Français** | [Español](43-systems.es.md) | [Português](43-systems.pt.md) | [日本語](43-systems.ja.md) | [中文](43-systems.zh.md) | [한국어](43-systems.ko.md)

Où GrazySAI fonctionne, comment il est construit et ce qui a été vérifié (octobre 2026).

## Android 10+ (ARM64) · 1.5.1

[`GrazySAI-1.5.1-android-arm64-signed.apk`](https://github.com/grazyping/GrazySAI/releases/download/v1.5.1/GrazySAI-1.5.1-android-arm64-signed.apk)

Ouvrez le fichier sur votre appareil et confirmez l’installation. Utilisez le sélecteur de fichiers du système pour ouvrir et enregistrer vos dessins.

Touchez la toile avec deux doigts pour annuler ou trois pour rétablir. Un appui long ouvre la palette rapide. Si vous utilisez un stylet, vous pouvez désactiver le dessin au doigt dans les paramètres.

## Résumé

| Système | Build | Vérifié |
|---|---|---|
| Linux x86_64 (X11, Wayland via XWayland) | main, `cargo build --release` | machine du développeur (KDE Plasma), écran Xvfb caché |
| Windows 10 et 11 x86_64 | main, cible `x86_64-pc-windows-gnullvm` | vrai Windows 11, Wine |
| Windows 7, 8, 8.1 x86_64 | séparée, `tools/build-win7.sh` | Wine en mode Windows 7 (pas sur un vrai Windows 7) |
| FreeBSD 15 x86_64 | séparée, `tools/build-freebsd.sh` (sur Linux) | machine virtuelle FreeBSD 15.1, Xvfb : fenêtre, menus, un trait |
| Windows Vista et XP | aucune | voir « Windows XP et Vista » |

## Linux : bureaux et gestionnaires de fenêtres

Le programme est une fenêtre X11 ordinaire (dans une session Wayland — via XWayland : c'est
seulement ainsi que le stylet transmet la pression). Les fenêtres séparées (vues flottantes, bibliothèque de
pinceaux, panneaux) sont des fenêtres système.

Vérifié sur un écran caché (`tools/wm-check.sh` : fenêtre, menu, touches) : Openbox (base de LXDE et
LXQt), Fluxbox, IceWM, i3, bspwm, Metacity (GNOME Flashback). KDE Plasma est la machine du développeur
(X11 et Wayland). GNOME (Mutter), Xfce (xfwm4), Cinnamon (Muffin), MATE (Marco), awesome,
Sway et Hyprland n'ont pas pu être démarrés sans une session complète — les retours sont les bienvenus ; sur les
compositors Wayland le programme passe par XWayland.

## FreeBSD

Construit sur Linux : cible `x86_64-unknown-freebsd`, clang et lld de llvm-mingw, le
`base.txz` de FreeBSD 15.1 comme sysroot. Le stylet passe par XInput 2, comme sur Linux (le cfg `xdg` dans
`build.rs` : Linux et FreeBSD sont des bureaux freedesktop). Paquets nécessaires : `xorg` (ou
`xorg-vfbserver` pour les vérifications), `mesa-dri`, `mesa-libs`, `libxkbcommon`.

Installation : le paquet de la version — `pkg add grazysai-VERSION.pkg` (`pkg` tire Mesa et les
bibliothèques X11 lui-même), ou l'archive `freebsd-x86_64.tar.gz`. Le paquet est construit par
`tools/freebsd/mkpkg.sh` (`pkg create` dans une machine virtuelle FreeBSD).

## Windows 7, 8 et 8.1

La bibliothèque standard de Rust exige Windows 10 depuis la 1.78. Pour Windows 7 — la
cible `x86_64-win7-windows-gnu` (tier 3) : Rust nightly et `-Zbuild-std`. En plus :

- dans la table d'import, `combase.dll` devient `ole32.dll` (où `CoTaskMemFree` se trouve sur Windows
  7), et `PathCchStripPrefix` (absent avant Windows 8, utilisé par le presse-papiers) vient d'un minuscule
  `gspathcch.dll` placé à côté du programme ;
- l'Universal C Runtime est nécessaire (mise à jour KB2999226 ; généralement présent sur un Windows 7
  SP1 mis à jour) et un pilote graphique avec OpenGL 2.0 ou plus récent.

Le programme de mise à jour intégré (« Aide → Vérifier les mises à jour ») utilise le `curl` et le `tar` système : Windows 7/8
et FreeBSD ne les ont pas par défaut — téléchargez l'archive de la version à la main sur ceux-là.

## Windows XP et Vista

Théorie, pas de build :

- Rust ne prend pas officiellement en charge XP ; il y a le projet rust9x (Rust 1.76 et
  cibles `*-rust9x-windows-*`), mais GrazySAI utilise des fonctionnalités du langage plus récentes que 1.76, et rust9x
  lui-même est « pas stable ».
- La couche fenêtre et OpenGL (winit, glutin) cible Windows 7+ : elle a besoin des API de Windows 7 (touch
  input, DPI, DWM). Sur XP, il faudrait remplacer la couche fenêtre et faire le dessin en logiciel.
- Les pilotes XP avec OpenGL 2.0+ sont rares ; les vieilles cartes n'ont que OpenGL 1.1 (le moteur logiciel Windows).
- Vista : la cible `win7` utilise par endroits les API de Windows 7 ; tourner sur Vista n'est ni vérifié ni promis.

Conclusion : XP et Vista nécessiteraient un programme léger séparé (32 bits, rendu logiciel, sa propre
fenêtre Win32) — un projet séparé, pas un build de GrazySAI.

## Sources

- Rust : [rust9x](https://github.com/rust9x/rust/wiki), [état de XP](https://github.com/rust-lang/compiler-team/issues/378), [discussion](https://internals.rust-lang.org/t/is-there-a-timeline-for-officially-ending-xp-support/11109)
- FreeBSD : [images de VM et base.txz](https://download.freebsd.org/releases/)