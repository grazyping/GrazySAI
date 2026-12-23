# GrazySAI

[English](../../README.md) | [Русский](README.ru.md) | [Українська](README.uk.md) | [Deutsch](README.de.md) | **Français** | [Español](README.es.md) | [Português](README.pt.md) | [日本語](README.ja.md) | [中文](README.zh.md) | [한국어](README.ko.md)

**Un logiciel de peinture gratuit pour le dessin et l'animation, avec une sensation et un
moteur de pinceaux modélisé sur PaintTool SAI 2.** Il fonctionne sous Windows, Linux, FreeBSD et Android, marche avec des tablettes graphiques et ouvre les fichiers `.sai2`
ainsi que les fichiers `.sai` de PaintTool SAI 1. Version 1.5.3.

![GrazySAI : la fenêtre de peinture avec le navigateur, la roue chromatique, les calques et les outils](../screenshot.png)

## Essayez en une minute

1. Ouvrez [**Releases**](https://github.com/grazyping/GrazySAI/releases/latest) et choisissez le fichier adapté à votre système.
2. Sur ordinateur, décompressez l’archive et lancez le programme. Sur Android, installez l’APK signé.
   - **Android 10+ (ARM64)** — [`GrazySAI-1.5.3-android-arm64-signed.apk`](https://github.com/grazyping/GrazySAI/releases/download/v1.5.3/GrazySAI-1.5.3-android-arm64-signed.apk)
   - **Windows** : `GrazySAI-…-windows-x86_64.zip` → `GrazySAI.exe` (Windows 7 et 8 ont leur propre archive).
   - **Linux** : `GrazySAI-…-linux-x86_64.tar.gz` → `./GrazySAI` · [AppImage](https://github.com/grazyping/GrazySAI/releases/download/v1.5.3/GrazySAI-1.5.3-x86_64.AppImage) · [Flatpak](https://github.com/grazyping/GrazySAI/releases/download/v1.5.3/GrazySAI-1.5.3-x86_64.flatpak).
   - **FreeBSD** : un paquet `.pkg` ou une archive.
3. **Ordinateur** — Dessinez. Pour ouvrir un dessin, déposez le fichier sur la fenêtre.

Le programme se met à jour depuis GitHub : quand une nouvelle version sort, une notice
discrète apparaît dans la barre de menus. L'interface parle 10 langues et choisit la
vôtre automatiquement.

## Ce que vous pouvez faire

**Peindre**
- Des pinceaux qui se comportent comme ceux de SAI : crayon, aérographe, pinceau,
  aquarelle, marqueur, gomme. Ils mélangent la peinture avec la toile — mélange,
  dilution, persistance. Un stabilisateur pour les lignes fluides.
- Des calques avec des dossiers, découpage, masques, les 28 modes de fusion, la texture
  du papier, des effets de calque (Fringe, Binary Color) et des styles de calque
  (contour, ombre, lueur).
- Sélections (rectangle, lasso, baguette magique), transformation, remplissage au
  pot de peinture, filtres, règles (ligne, ellipse), courbes et formes sur les calques
  de trait, calques de texte.
- Une bibliothèque de pinceaux avec vos propres formes et textures ; les pinceaux de
  SAI 2, Photoshop, Krita et Clip Studio peuvent être importés. Un programme séparé
  d'**atelier de pinceaux** (`GrazySAI-Studio`) aide à concevoir des pinceaux et des plugins.

**Animer**
- Une timeline avec des dossiers d'animation et des cel, onion skin, lecture et export
  vers GIF, APNG, images PNG et MP4.
- Animation **Puppet** comme dans After Effects : épinglez une image et tirez-la, tout
  le maillage suit. Les épingles reçoivent des clés sur la timeline.

**Travailler en 3D**
- Des calques 3D à partir de modèles glTF, VRM, OBJ, FBX, PMX et COLLADA, avec des
  poses, une caméra et la conversion en traits pour le calquage.

**Faites de la fenêtre la vôtre**
- Des panneaux qui s'arriment comme dans Clip Studio (« Fenêtre → Panneaux ancrables »),
  des espaces de travail, la recherche de commandes (Ctrl+Shift+P), une barre d'accès
  rapide, vos propres raccourcis et boutons de stylo, des actions automatiques
  (enregistrez une séquence de commandes et rejouez-la avec un bouton).

**Échanger des fichiers**
- Lit les fichiers `.sai` de PaintTool SAI 1 ; lit et écrit `.sai2` (y compris les
  anciens fichiers SAI 2), PSD et PSB avec calques, OpenRaster, PNG, JPEG, WebP, TIFF,
  BMP, TGA et QOI.
- Ouvre les fichiers `.clip` de Clip Studio Paint : les calques raster et les dossiers
  restent modifiables ; les modèles 3D intégrés deviennent des calques 3D modifiables
  masqués ; les autres objets sans raster décodé utilisent l'aperçu intégré. Enregistrez
  les modifications en `.sai2`, PSD ou OpenRaster.
- **GrazySAI Convert** (`GrazySAI-Convert`) convertit des lots entiers d'images et de
  modèles 3D d'un format à un autre, y compris les modèles 3D `.clip` intégrés en OBJ
  ou GLB.

**Tablettes** : la pression du stylo, l'inclinaison et la rotation fonctionnent sous
Linux (XInput 2) et Windows (Windows Ink, WinTab). Un stylo et une tablette virtuels
sont inclus pour tester sans matériel.

## En savoir plus

- [**Manuel d’utilisation**](../i18n/manual.fr.md)
- [**Feuille de route**](../roadmap/ROADMAP.fr.md) · [Milestones](https://github.com/grazyping/GrazySAI/milestones)
- Trouvé un bug ou envie d'une fonctionnalité ? Ouvrez un [issue](https://github.com/grazyping/GrazySAI/issues).
  Une courte description et, si possible, le fichier qui montre le problème aident le plus.
- Les traductions sont des fichiers texte simples dans `crates/paint-app/lang/` (voir ci-dessous).

La documentation technique dans `docs/` (formats de fichiers, algorithmes) est rédigée en russe.

## Compiler à partir des sources

```bash
cargo build --release -p paint-app      # éditeur : target/release/GrazySAI [file.sai2]
cargo build --release -p paint-studio   # atelier de pinceaux
cargo build --release -p paint-convert  # convertisseur
cargo build --release -p paint-cli      # ligne de commande : comparaisons, rendu, inspection .sai2
cargo test --workspace --release
```

Compilation Windows depuis Linux : cible `x86_64-pc-windows-gnullvm`, linker llvm-mingw
(chemin dans `.cargo/config.toml` — ajustez-le pour votre machine).

Les tests qui utilisent les fichiers d'exemple de l'auteur les cherchent dans `~/SAI2`
(ou dans `SAI2_SAMPLES`) ; si les fichiers manquent, ces tests sont ignorés.

## Traductions

Chaque langue est un fichier texte simple `crates/paint-app/lang/<code>.txt` avec des
lignes `texte source russe = traduction` ; `{0}`, `{1}` sont des valeurs insérées par le
programme. Le test `every_key_is_translated` (`cargo test -p paint-app`) vérifie que
chaque chaîne d'interface a une traduction dans chaque fichier. Les corrections et
nouvelles langues sont les bienvenues sous forme de pull requests.

## Structure du projet

| Répertoire | Quoi |
|---|---|
| `crates/paint-core` | Pixels, tuiles, calques, mélange, moteur de pinceaux, traits, formes vectorielles, rééchantillonnage, animation, puppet |
| `crates/paint-formats` | `.sai2`, PSD, OpenRaster et lecture/écriture d'images ; le tableau des formats partagé |
| `crates/paint-app` | La fenêtre de l'éditeur (egui), traductions dans `lang/` |
| `crates/paint-3d` | Modèles 3D : lecture, poses, rendu, export vers GLB et OBJ |
| `crates/paint-studio` | Atelier de pinceaux et de plugins |
| `crates/paint-convert` | Convertisseur par lots |
| `crates/paint-cli` | Ligne de commande pour les comparaisons avec le programme de référence |
| `crates/pen-test` | Journal d'événements du stylo (Windows Ink, WinTab, XInput 2) |
| `crates/virtual-tablet` | Tablette virtuelle via `/dev/uinput` (Linux) |
| `docs/` | Plan, format `.sai2`, les règles du programme en nos propres mots, comparaisons, interface |
| `tools/` | Release, vérifications sur un affichage caché, stylo virtuel |

## À propos du nom et de la licence

Avant la version 0.8.42, GrazySAI s'appelait **SOsai**. L'archive finale de compatibilité
SOsai renvoie vers les [nouvelles versions de GrazySAI](https://github.com/grazyping/GrazySAI/releases/latest) ;
les prochaines versions utilisent uniquement le nom GrazySAI.

MIT — voir [LICENSE](../../LICENSE). GrazySAI est un projet indépendant et n'est pas affilié à
SYSTEMAX Software Development, l'auteur de PaintTool SAI ; les noms SAI et PaintTool SAI
appartiennent à leur propriétaire. Le code est écrit de zéro à partir du comportement
observé du programme et de son format de fichier ; il n'y a pas de code PaintTool SAI
dans ce dépôt.