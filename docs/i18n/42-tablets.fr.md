# Tablettes graphiques

[English](42-tablets.en.md) | [Русский](../42-tablets.md) | [Українська](42-tablets.uk.md) | [Deutsch](42-tablets.de.md) | **Français** | [Español](42-tablets.es.md) | [Português](42-tablets.pt.md) | [日本語](42-tablets.ja.md) | [中文](42-tablets.zh.md) | [한국어](42-tablets.ko.md)

Comment GrazySAI reçoit le stylet et ce que le pilote doit fournir. Réuni d'après la documentation
des fabricants, le noyau Linux et les discussions d'utilisateurs (octobre 2026).

## D'où le programme prend le stylet

| Système | Méthode | Donne | Comment activer |
|---|---|---|---|
| Windows | **WinTab** (`Wintab32.dll` installée par le pilote) | pression, inclinaison, rotation, l'extrémité arrière du stylet | «Paramètres → Windows : stylet via WinTab» (pour l'instant désactivé par défaut : pas encore vérifié sur une vraie tablette — dites-nous si cela fonctionne chez vous) |
| Windows | **Windows Ink** (système) | pression | par défaut ; case «Windows Ink» dans le pilote |
| Linux, X11 et XWayland | **XInput 2** | pression, inclinaison, rotation, l'extrémité arrière du stylet | rien à faire |
| Linux, Wayland direct | `zwp_tablet_v2` | — | pas encore : la fenêtre s'ouvre via XWayland |
| FreeBSD | XInput 2 (comme Linux) | pression, inclinaison | voir le thème «Systèmes» (43-systems.fr.md) |

Si les deux méthodes Windows fonctionnent, WinTab est pris tant qu'il envoie des paquets ; sans eux —
Windows Ink. La barre d'état montre d'où vient la pression : «stylet (WinTab)», «stylet (Windows Ink)»,
«stylet (XInput 2)» ou «souris».

L'inclinaison et la rotation alimentent la dynamique du pinceau : les entrées «Inclinaison du stylet»,
«Vers où le stylet est incliné», «Rotation du stylet» (panneau du pinceau → «Dynamique»).

Au-dessus de la toile, le curseur système est masqué quand le cercle de taille du pinceau ou le
curseur-point est activé : le pointeur dessiné par le programme reste visible même quand on travaille
avec la tablette via XInput 2.

## Marques et pilotes

| Marque | Gammes | Windows : WinTab / Ink | Linux |
|---|---|---|---|
| Wacom | One, Intuos, Intuos Pro, Cintiq, Cintiq Pro, Movink | les deux (WinTab est natif pour Wacom) | pilote noyau `wacom` et `xf86-input-wacom` / libinput |
| XP-Pen | Deco, Deco Pro, Artist, Artist Pro, Innovator | les deux ; Ink est une case dans le pilote | `hid-uclogic` dans le noyau (modèles UGEE v2, Artist 24 Pro depuis 6.19) et le pilote propre à XP-Pen |
| Huion | Inspiroy, Kamvas, Kamvas Pro | les deux ; Huion conseille d'aligner le mode du pilote sur celui du programme | `hid-uclogic` / DIGImend et le pilote propre à Huion |
| Gaomon | S, M, PD | les deux | `hid-uclogic` (beaucoup de modèles partagent les contrôleurs Huion) |
| UGEE | M, S, U, Ugee 2150 | les deux | `hid-uclogic` (Linux 5.1 et plus tard) |
| Veikk | A, VK, Studio | les deux | le pilote propre à Veikk ; en partie dans le noyau |
| Xencelabs | Pen Tablet, Pen Display | les deux | le pilote propre à Xencelabs |
| Parblo, Artisul, Simbans, BOSTO | divers | habituellement les deux | le plus souvent `hid-uclogic` ou HID générique |

Conseil Windows : s'il n'y a pas de pression, basculez «Windows Ink» dans le pilote (activé/désactivé)
et relancez le pilote et GrazySAI ; dans GrazySAI, WinTab peut être désactivé dans les paramètres.

## Ce que les pilotes installent (vérifié sur les pilotes eux-mêmes, octobre 2026)

Les pilotes Linux officiels ont été téléchargés et démontés : XP-Pen 4.0.15, Huion 15.0.0.162,
UGEE 4.3.4, Veikk 3.5.10, Xencelabs 1.3.0 (le lien Gaomon 16.0.0.49 n'a rendu aucun fichier). Tous
lisent la tablette eux-mêmes et créent un stylet virtuel via `/dev/uinput` ; en X11 ses axes s'appellent
«Abs Pressure», «Abs Tilt X», «Abs Tilt Y» — exactement ceux que lit GrazySAI. Donc la pression et
l'inclinaison arrivent de la même façon avec le pilote du fabricant ou sans lui (pilote noyau `wacom` /
`hid-uclogic`).

Windows : le pilote XP-Pen 4.0.19 a été installé sur le PC de test — il pose `Wintab32.dll` ; GrazySAI
avec WinTab activé la charge et, sans tablette branchée, écrit «WinTab est là mais aucune tablette trouvée
— Windows Ink».

Déballés sans les lancer, les pilotes Windows : Wacom 6.4.12-3, Gaomon 16.0.0.194, XP-Pen 4.0.19. Chez
Wacom et Gaomon, la `Wintab32.dll` (x86 et x64 ; chez Wacom aussi ARM64) rend toutes les fonctions que
GrazySAI appelle, y compris `WTInfoW` et `WTOpenW` ; dans l'installateur XP-Pen 4.0.19, la bibliothèque
est emballée plus profondément et n'a été lue que sur le PC de test. Le pilote Gaomon garde une liste de
programmes dans `WintabMapMode.ini` (SAI et SAI2 y sont, GrazySAI non — donc le mode par défaut
s'applique). Les unités d'inclinaison sont fixées par le pilote, c'est pourquoi GrazySAI les prend
maintenant dans `DVC_ORIENTATION` au lieu de supposer des dixièmes de degré ; l'extrémité arrière du
stylet est aussi détectée par `TPS_INVERT`. Rien de tout cela n'a été vérifié avec une vraie tablette
sous Windows. Le pilote Windows de Huion n'a pas été téléchargé : sa page ne donne aucun lien direct.

Wacom : le pilote X11 `xf86-input-wacom` 1.2.3 (vérifié dans ses sources) étiquette les axes de la même
façon — «Abs Pressure», «Abs Tilt X/Y», et la rotation de l'Art Pen ainsi que la molette «Abs Rotation Z»
et «Abs Wheel», que GrazySAI lit aussi. Les pilotes Windows de Wacom, Huion et Gaomon ne se
téléchargent que depuis des pages de sélection de modèle sans liens directs, donc ils ne sont pas
analysés.

## Modèles vérifiés

| Modèle | Système | Méthode | Ce qui a été vérifié |
|---|---|---|---|
| XP-Pen Artist 24 Pro | Linux (X11, XWayland) | XInput 2 | pression, extrémité arrière du stylet |
| Stylet virtuel (`PAINT_VIRTUAL_PEN`) | Linux, Windows (Wine) | Windows Ink | pression, appuis, gomme |
| — | Windows sous Wine, sans tablette | WinTab | démarre ; sans tablette reste sur Windows Ink ; WinTab pas encore vérifié avec une vraie tablette |

Les autres modèles — grâce aux retours : écrivez dans [Issues](https://github.com/grazyping/GrazySAI/issues)
quel modèle et ce que montre la barre d'état.

## Sources

- Huion : [la pression ne fonctionne pas dans une application](https://support.huion.com/en/support/solutions/articles/44002618549), [réglages du pilote V15](https://support.huion.com/en/support/solutions/articles/44002356041)
- Krita : [WinTab et Windows Ink](https://krita-artists.org/t/difference-between-wintab-and-windows-ink-input/12781)
- Noyau Linux : [XP-Pen Artist 24 Pro dans 6.19](https://www.phoronix.com/news/Linux-6.19-XP-PEN-Artist-24-Pro), [ajouts UC-Logic dans 5.1](https://www.phoronix.com/news/Linux-5.1-UC-Logic-Additions), [XP-Pen Deco L](https://www.phoronix.com/news/Linux-5.20-XP-PEN-Deco-L), [DIGImend](https://github.com/DIGImend/digimend-kernel-drivers/releases)