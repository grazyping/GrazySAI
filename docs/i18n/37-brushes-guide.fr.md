# Vos propres pinceaux GrazySAI : les créer et les partager

[English](37-brushes-guide.en.md) | [Русский](../37-brushes-guide.md) | [Українська](37-brushes-guide.uk.md) | [Deutsch](37-brushes-guide.de.md) | **Français** | [Español](37-brushes-guide.es.md) | [Português](37-brushes-guide.pt.md) | [日本語](37-brushes-guide.ja.md) | [中文](37-brushes-guide.zh.md) | [한국어](37-brushes-guide.ko.md)

Un pinceau est un fichier `.gsbrush` (un pinceau) ou `.gsbrushes` (un ensemble). Le plus simple pour
en créer un est l'atelier **GrazySAI Studio** qui accompagne GrazySAI (`GrazySAI-Studio`, sous
Windows `GrazySAI-Studio.exe`). Structure du fichier — [docs/35-gsbrush-format.md](../35-gsbrush-format.md).

## En 5 minutes

1. Ouvrez GrazySAI et GrazySAI Studio en même temps.
2. Dans l'atelier, onglet « Pinceau » : « Nouveau » → un type (crayon, pinceau, aquarelle…), un nom.
3. « Pointe » → « Créer : spray » (ou « Ajouter une image… » pour votre propre image).
4. « Dynamique » → « + Lien… » → « Aléatoire → Dispersion », soulever le point droit de la courbe.
5. Regardez le trait d'exemple — il est redessiné à chaque changement ; vous pouvez dessiner sur la
   bande de test.
6. **« Exporter vers GrazySAI »** — le pinceau apparaît à la fin de la grille du programme de
   peinture, étiqueté « Studio ». Peignez avec, revenez à l'atelier, ajustez, « Exporter » à nouveau
   — le pinceau est remplacé.
7. Terminé — « Enregistrer sous… » (`.gsbrush`) et envoyez le fichier. Le destinataire l'ouvre avec
   « Fichier → Ouvrir » ou le glisse sur la fenêtre GrazySAI.

## De quoi se compose un pinceau

| Section | Ce que ça donne |
|---|---|
| Type | comportement : crayon — peinture uniforme ; pinceau et aquarelle — mélange avec la toile ; gomme |
| Taille et densité | diamètre, opacité, pression dessus ; dureté du bord ; espacement des empreintes |
| Mélange | pour pinceau, aquarelle, marqueur : combien de couleur de toile et de transparence est captée |
| Pointe | un cercle ou une image ; « Rotation », « Épaisseur » (écraser), « le long du trait » (tourner avec le trait), une série d'images « aléatoire » |
| Texture | un motif qui retient la peinture (ses parties sombres) |
| Dynamique | liens « entrée → courbe → paramètre » : pression, vitesse, direction, distance, aléatoire → taille, densité, rotation, épaisseur, dispersion |
| Depuis un plugin | dynamique personnalisée écrite en Luau (docs/36-plugins.en.md) |

## Recettes

| Pinceau | Comment |
|---|---|
| Stylo calligraphique | pointe cercle, épaisseur 20 %, rotation 45° |
| Stylo qui s'affine à la fin | « Distance → Taille » avec une courbe descendant à droite ; échelle 300–600 px |
| Spray | pointe « spray », espacement 0.5–1 ; « Aléatoire → Dispersion » et « Aléatoire → Rotation » |
| Craie | pointe « craie », « Aléatoire → Rotation », densité 70 % |
| Pinceau sec | type « Pinceau », une texture, « Vitesse → Densité » avec une courbe descendante |
| Motif tampon | votre propre image, espacement 1.2–2 (les empreintes ne fusionnent pas) |

## Images de pointe

- PNG avec transparence : la peinture est la partie opaque ; sans transparence : la peinture est la
  partie sombre.
- Les pinceaux GIMP (`.gbr`, `.gih` — un ensemble), Photoshop (`.abr`), les pointes des pinceaux Krita
  et Clip Studio Paint fonctionnent aussi (ouvrez-les simplement dans GrazySAI).
- Le côté long de l'image est réduit à 512 px — un pinceau n'en demande pas plus.

## Partager

Un fichier de pinceau est un zip ordinaire : envoyez-le, mettez-le sur un site ou dans un dépôt. Il
ne contient que des réglages et des images ; le programme les vérifie à l'ouverture (tailles, noms
sans chemins). Il n'y a pas encore de catalogue de pinceaux partagé ; quand il y en aura un, ce sera
un dépôt ouvert avec une liste de fichiers.