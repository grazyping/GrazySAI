# Plan 1.4.0 — de Clip Studio Paint

[English](44-plan-1.4.en.md) | [Русский](../44-plan-1.4.md) | [Українська](44-plan-1.4.uk.md) | [Deutsch](44-plan-1.4.de.md) | **Français** | [Español](44-plan-1.4.es.md) | [Português](44-plan-1.4.pt.md) | [日本語](44-plan-1.4.ja.md) | [中文](44-plan-1.4.zh.md) | [한국어](44-plan-1.4.ko.md)

Renseignements avant le travail (octobre 2026) : comment c'est fait dans Clip Studio Paint
(CSP) et d'autres programmes, ce que GrazySAI a déjà, comment faire. Il n'y a pas encore de
code pour cette section.

## 1. Auto Actions

**Dans CSP** il y a la palette « Auto Actions » (Fenêtre) : bouton d'enregistrement, les étapes,
stop ; lancement par double-clic ou « Lecture », on peut commencer à l'étape choisie. Les
étapes se modifient : copier, réordonner, supprimer, désactiver par une coche. Les actions
sont regroupées en ensembles (comme des dossiers), les ensembles se partagent via Clip Studio
Assets. On enregistre les commandes des menus et des boîtes de dialogue (filtres, calques,
sélection, transformation) ; le dessin sur la toile, le changement d'outil, l'annulation et le
réordonnancement des calques ne s'enregistrent pas. Similaire aux « Actions » de Photoshop.

**Chez nous :** l'enregistrement de processus (`.gsrec`) écrit chaque étape du dessin pour la
vidéo, mais pas les commandes ; les plugins Lua appellent les commandes du programme.

**Comment faire :** chaque commande de menu a son nom et ses paramètres (les mêmes que les
plugins voient) ; un enregistrement est une liste « commande + paramètres de boîte de dialogue »
dans un fichier d'ensemble (texte, comme `.gsbrush`) ; une palette d'actions avec des ensembles,
des coches, « lecture depuis la sélection » ; une action est une entrée d'historique (annulation
entière). L'échange — par fichier d'ensemble.

## 2. Styles de calque et Gradient Map

**Dans CSP :** « Layer Property » : **bordure** (un trait plein de l'épaisseur et de la couleur
données, ou une « lisière aquarelle »), **ton** (réseau de points), **couleur du calque**
(recoloriage dans une seule couleur) ; pour les calques vectoriels et les dossiers, pareil. **Gradient
Map** est un calque de correction : les couleurs des calques du dessous sont converties en dégradé selon la
luminosité (les nœuds — couleurs du sombre au clair) ; il y a des ensembles de
dégradés, l'édition par double-clic, un masque de calque ; pareil dans « Édition » — aussitôt
et sans retour en arrière. Dans Photoshop il y a les « Styles de calque » (contour, ombre portée, ombre
interne, lueur, biseautage, surcouche couleur/dégradé) et un calque de remplissage « Gradient
Map ».

**Chez nous :** « effets de calque » comme dans SAI (texture et effet), masques, modes de
fusion, filtres « Teinte et saturation », « Luminosité et contraste » ; pas de calques de
correction.

**Comment faire :** calques de correction (un nouveau type de calque : des paramètres au lieu
des pixels, agit sur tout ce qu'il y a dessous dans son dossier) — Gradient Map, niveaux, courbes,
ton/saturation ; styles de calque — une liste d'effets sur un calque, calculés à la composition :
bordure, ombre, lueur, surcouche couleur, ton. Dans `.sai2` de SAI 2017 il n'y a pas ça — à
stocker dans un bloc propre (comme le calque 3D), et écrire dans le calque lui-même l'image
finie, pour que SAI voie le résultat. PSD : styles de calque et Gradient Map sont des blocs PSD
natifs (`lfx2`, `grdm`), lisibles et écrivables.

## 3. Report depuis d'autres programmes (3D)

**Dans CSP** on accepte : les formats propres `cs3c`, `cs3o`, `cs3s`, ainsi que FBX, 6KT, 6KH
(Shade), LWO, LWS (LightWave), OBJ, GLB, glTF, VRM. **Cinema 4D** ne donne pas son format
`.c4d` vers l'extérieur, mais il enregistre FBX, glTF, Alembic, COLLADA (1.4/1.5), OBJ et USD —
le chemin de C4D vers nous : **FBX ou glTF**. Pareil pour Blender, Maya, 3ds Max, Houdini,
ZBrush, Daz Studio, VRoid, MMD (PMX via Blender).

**Chez nous :** glTF/GLB et OBJ (squelette, poses, morphs, textures) ; en 1.4.0 on ajoute FBX
(ufbx), VRM, PMX et COLLADA.

**À ajouter (selon l'utilité) :**
1. **FBX** — le format d'échange principal (C4D, Maya, Max, Mixamo, Daz). Lecteur : la
   bibliothèque ufbx (C, une paire de fichiers, licence MIT/domaine public ; il y a une liaison
   Rust `ufbx`).
2. **VRM** — c'est glTF avec des extensions (VRoid, avatars) : le squelette se lit déjà,
   ajouter les noms d'os VRM, les expressions du visage (blend shapes), les matériaux MToon —
   simplifié.
3. **COLLADA (`.dae`)** — XML, vieux paquets et SketchUp.
4. **USD/USDZ**, **Alembic** — des bibliothèques lourdes (C++), surtout pour l'animation et le
   cache ; reporter, conseiller l'export vers glTF.
5. **PMX** (MikuMikuDance) — un format binaire simple, beaucoup de modèles de personnages.

## 4. Réglage de l'interface par l'utilisateur

**Dans CSP :** « Command Bar » (icônes des commandes de menu et des outils), « Quick Access »
(plusieurs ensembles, avec libellés, déplaçable), espaces de travail (disposition des palettes
enregistrée et changeable), raccourcis personnalisés pour tout (avec conflits), « touches
modificatrices » (ce que Maj/Ctrl/Alt/Espace font dans chaque outil), réglage des touches
latérales de la tablette. **Krita :** les docker en n'importe quel ordre, enregistrés comme
espaces de travail, les barres d'outils éditées par clic droit (ordre, libellés, taille des
icônes), recherche par commande, deux raccourcis par commande, « entrée toile » (gestes du
stylet et de la souris). **Photoshop :** espaces de travail, menu personnalisé (cacher des
points, les colorer), barre d'outils personnalisée.

**Chez nous :** « Raccourcis… » (raccourcis propres), disposition des panneaux (gauche/droite,
panneaux séparés), échelle de l'interface, thème sombre, plugins Lua.

**Comment faire :** espaces de travail (nom → disposition et visibilité des panneaux, échelle,
thème) ; un panneau « Quick Access » avec n'importe quelles commandes (les icônes Phosphor des
menus) et plusieurs ensembles ; recherche par commande (comme Ctrl+Maj+P) ; réglage des gestes
de la toile (ce que font Espace, bouton droit, boutons du stylet) ; boutons du stylet et touches
de la tablette — leur attribuer des commandes (de la section « Tablets »).

## Sources

- CSP : [Auto Actions](https://help.clip-studio.com/en-us/manual_en/720_preferences/Auto_Actions.htm), [Layer Property](https://help.clip-studio.com/en-us/manual_en/180_layers/Layer_properties.htm), [Gradient Map](https://www.clip-studio.com/site/gd_en/csp/userguide/csp_userguide/500_menu/500_menu_layer_shikichou_gradation.htm), [import 3D](https://help.clip-studio.com/en-us/manual_en/660_3d/Importing_3D_Files.htm), [espace de travail](https://tips.clip-studio.com/en-us/articles/4626), [raccourcis](https://tips.clip-studio.com/en-us/articles/5167)
- Cinema 4D : [formats d'échange](https://help.maxon.net/c4d/en-us/)
- FBX : [ufbx pour Rust](https://docs.rs/crate/ufbx/0.11.0)
- Krita : [navigation et réglage](https://docs.krita.org/Navigation)