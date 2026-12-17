# Enregistrement du processus : structure du fichier (`.gsrec`)

[English](40-recording.en.md) | [Русский](../40-recording.md) | [Українська](40-recording.uk.md) | [Deutsch](40-recording.de.md) | **Français** | [Español](40-recording.es.md) | [Português](40-recording.pt.md) | [日本語](40-recording.ja.md) | [中文](40-recording.zh.md) | [한국어](40-recording.ko.md)

Un enregistrement est un fichier à côté de l'image (`picture.sai2.gsrec`), qui ne fait qu'être
ajouté à la fin. Code — `crates/paint-formats/src/record.rs`, menu et fenêtre —
`crates/paint-app/src/recording.rs`.

## Comment il est écrit

- Chaque calque a un numéro `Layer::uid` (un calque copié reçoit le sien). La numérotation
  commence à « la seconde du lancement × 2²⁰ », afin que les numéros ne se répètent pas même
  entre les lancements ; quand un enregistrement est repris, les calques reprennent les numéros
  de son dernier calque de trame (même profondeur, type et nom).
- Le document tient un journal de modifications (`Document::journal`) : quelles tuiles 256×256 de
  quel calque ont changé, quel calque a changé dans son ensemble (insertion, suppression, courbes,
  masque), si la toile a changé. L'historique, undo et redo le remplissent.
- Une fois par trame de fenêtre (pas pendant un trait de pinceau), l'enregistreur prend le journal
  et écrit les tuiles, puis une trame — l'arborescence des calques avec propriétés. La compression
  et les écritures disque se font dans un thread séparé ; le fichier est vidé après chaque trame,
  donc en cas de panne on perd au plus une étape.
- Chaque lancement d'enregistrement commence par une trame complète (toile et tous les calques).

## Enregistrements

En-tête `GSREC\x01\0\0`, puis enregistrements : type (1 octet), longueur (u32 LE), données.

| Type | Données |
|---|---|
| `K` toile | largeur u32, hauteur u32, fond RGBA (A = 0 — transparent) |
| `C` calque vidé | numéro de calque u64 |
| `T` tuile | numéro de calque u64, x i32, y i32 (en tuiles), drapeau : 1 — puis directement RGBA8 256×256, compressé deflate ; 0 — tuile vide |
| `S` arrêté | vide : l'utilisateur a arrêté l'enregistrement (ouvrir l'image ne le reprend pas automatiquement) |
| `F` trame (étape) | temps, ms depuis 1970 (u64), fond RGBA, nombre de nœuds u32, nœuds : numéro u64, profondeur u8, drapeaux u8 (1 visible, 2 dossier, 4 écrêtage, 8 dossier passante), opacité u8, mode u8 (index dans `BlendMode::ALL`), longueur du nom u16, nom UTF-8 |

Un dernier enregistrement tronqué (panne en pleine écriture) est sauté à la lecture.

## Export

Les tuiles sont regroupées par numéro de calque ; à chaque étape choisie, un document est reconstruit
depuis l'arborescence de la trame (les calques exclus deviennent invisibles), fusionné, réduit (côtés
pairs), filigrané et transformé en trame APNG (crate `png`, seul le rectangle modifié). Le fichier est
lu en une seule passe, les tuiles décompressées au besoin, et la vidéo part directement sur le disque :
1500 traits de pinceau sur une toile 3000×3000 (enregistrement 95 Mo) exportés en ~35 s avec ~110 Mo
de mémoire. Les étapes sont choisies uniformément pour que la vidéo dure le temps choisi ; la dernière
étape est toujours incluse. Avec mot de passe, la vidéo part dans un zip chiffré AES-256 (crate `zip`).

Pourquoi APNG plutôt que MP4 : les codecs H.264 et similaires sont brevetés, tandis qu'APNG s'ouvre
dans n'importe quel navigateur et est écrit par notre propre code. AV1 (`rav1e`) peut être ajouté
plus tard.