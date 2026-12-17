# Plugins GrazySAI : comment écrire le vôtre

[English](36-plugins.en.md) | [Русский](../36-plugins.md) | [Українська](36-plugins.uk.md) | [Deutsch](36-plugins.de.md) | **Français** | [Español](36-plugins.es.md) | [Português](36-plugins.pt.md) | [日本語](36-plugins.ja.md) | [中文](36-plugins.zh.md) | [한국어](36-plugins.ko.md)

Un plugin est un petit programme en langage **Luau** (une variante de Lua) qui ajoute des commandes
au menu « Plugins » et modifie le dessin ouvert. On peut écrire dans n'importe quel éditeur de
texte ; pas besoin de compilateur.
Exemples — dans le dossier [`plugins/examples/`](../../plugins/examples/).

Le plus pratique est d'écrire des plugins dans l'atelier **GrazySAI Studio** (onglet « Extension ») :
il y a des gabarits, le test sur l'image d'exemple avec les erreurs par ligne et le bouton
« Exporter vers GrazySAI » — le plugin apparaît aussitôt dans le menu du dessin ouvert. Ci-dessous —
comment faire la même chose à la main.

## Android · 1.5.1

Le navigateur de modules importe et exporte les fichiers via le sélecteur Android (SAF). Son presse-papiers interne permet de copier des fichiers entre dossiers. Exportez les fichiers à conserver avant de vider le cache privé de l’application.

## Premier plugin en 10 minutes

1. Créez un dossier avec deux fichiers.

   `plugin.txt` :

   ```
   id=myname.brighten
   name=Éclaircir
   version=1.0
   author=Moi
   description=Éclaircit le calque.
   api=1
   command.0.menu=Mes/Éclaircir
   command.0.function=brighten
   command.0.param.0=amount slider 0 100 1 30 Intensité, %
   ```

   `main.lua` :

   ```lua
   function brighten(p)
     local k = p.amount / 100
     canvas.map(function(r, g, b, a)
       return r + (255 - r) * k, g + (255 - g) * k, b + (255 - b) * k
     end)
   end
   ```

2. Emballez les deux fichiers dans un zip (sans dossier à l'intérieur) et renommez-le en
   `éclaircir.gsplugin`.
3. Dans GrazySAI : « Fichier → Ouvrir » ce fichier (ou glissez-le dans la fenêtre) → « Installer ».
4. « Plugins → Mes → Éclaircir » — une fenêtre s'ouvre avec le curseur « Intensité, % », puis « OK ».

Une erreur dans le code est affichée dans la barre d'état et dans la fenêtre « Plugins → Gérer les
extensions… » avec le numéro de ligne, par exemple `myname.brighten/main.lua:3: attempt to index nil`.

## `plugin.txt`

Texte ligne par ligne `clé=valeur` ; les lignes commençant par `#` sont des explications.

| Clé | Ce que c'est |
|---|---|
| `id` | nom du plugin en lettres latines, chiffres et `._-`, mieux « auteur.plugin » ; c'est par lui que le plugin est remplacé lors d'une nouvelle version |
| `name`, `version`, `author`, `description` | affichés à l'installation et dans la fenêtre « Plugins » |
| `api` | version de l'API (actuellement `1`) ; un plugin avec une version supérieure ne démarrera pas l'ancien programme |
| `command.N.menu` | chemin dans le menu « Plugins » : `Sous-menu/Commande` (les commandes de plugins différents avec le même sous-menu — ensemble) |
| `command.N.function` | nom de la fonction dans `main.lua` qui s'exécute sur la commande |
| `command.N.param.M` | champ de la fenêtre des paramètres (voir ci-dessous) ; sans champs, la commande s'exécute aussitôt |

Les commandes sont numérotées à partir de 0 (jusqu'à 64), les champs aussi à partir de 0 (jusqu'à 32).

Champs :

| Type | Entrée | Valeur dans la fonction |
|---|---|---|
| curseur | `id slider min max pas défaut Libellé` | nombre (pas 1 — entier) |
| case à cocher | `id check 0_ou_1 Libellé` | `0` ou `1` |
| choix | `id choice numéro Option1\|Option2\|… Libellé` | numéro d'option à partir de 0 |

La fonction reçoit une table de valeurs : `p.amount`, `p.mode` …

## API

Le plugin ne voit que ces fonctions et la partie sûre de la bibliothèque standard Luau (`math`,
`string`, `table`, `utf8`, `bit32`). Couleurs — nombres 0..255, sans prémultiplication par
l'opacité ; coordonnées — pixels de la toile, (0, 0) — le coin supérieur gauche.

| Fonction | Ce qu'elle fait |
|---|---|
| `canvas.width()`, `canvas.height()` | taille de la toile |
| `canvas.get(x, y)` → `r, g, b, a` | point du calque actuel (hors cadre — 0, 0, 0, 0) |
| `canvas.set(x, y, r, g, b[, a])` | placer un point (a par défaut 255) ; les valeurs fractionnaires sont arrondies, le superflu est tronqué à 0..255 |
| `canvas.map(f[, x0, y0, x1, y1])` | pour chaque point du cadre appeler `f(r, g, b, a, x, y)`, écrire ce qu'elle a renvoyé (`r, g, b[, a]`) ; cadre par défaut — la sélection, sans elle — toute la toile. Plus rapide que `get`/`set` un par un |
| `canvas.selection()` → `x0, y0, x1, y1` ou `nil` | cadre de la sélection (les limites droite et inférieure ne sont pas incluses) |
| `canvas.selected(x, y)` → 0..1 | dans quelle mesure le point est sélectionné (sans sélection — 1) |
| `canvas.bounds()` → `x0, y0, x1, y1` ou `nil` | cadre des points non vides du calque |
| `canvas.new_layer([nom])` | nouveau calque au-dessus du actuel ; ensuite `get`/`set`/`map` travaillent avec lui |
| `color.get()` → `r, g, b` | couleur principale |
| `color.set(r, g, b)` | changer la couleur principale |
| `log(…)` | ligne dans le journal de la fenêtre « Plugins » (jusqu'à 1000 lignes par lancement) |

Le plugin travaille avec le calque actuel si c'est un calque ordinaire (pas un dossier et pas un
calque de contours).

## Dynamique de pinceau personnalisée

Un plugin peut donner aux pinceaux une dynamique propre — une fonction appelée à chaque empreinte du
trait. Dans `plugin.txt` :

```
dynamics.0.name=Tremblement
dynamics.0.function=jitter
```

Dans `main.lua` :

```lua
function jitter(i)
  return { size = 0.6 + i.random * 0.6, angle = (i.random2 - 0.5) * 120, scatter = (i.random - 0.5) * 0.8 }
end
```

| Entrée (`i.…`) | Ce que c'est |
|---|---|
| `pressure` | pression 0..1 |
| `speed` | parcours de la pointe par un événement d'entrée, px |
| `direction` | direction du trait 0..1 (0 — à droite, 0,25 — vers le bas) |
| `distance` | parcours depuis le début du trait, px |
| `random`, `random2` | deux nombres aléatoires 0..1 par empreinte (le trait se répète à l'identique) |

| Sortie | Ce que c'est |
|---|---|
| `size`, `density`, `ratio` | multiplicateurs de taille, de densité et d'épaisseur de l'empreinte |
| `angle` | rotation de l'empreinte, degrés |
| `scatter` | décalage perpendiculairement au trait en fractions du diamètre (avec signe) |

Ce qui est absent de la réponse — ne change pas. Choisir la dynamique : réglages du pinceau →
« Dynamique » → « Depuis l'extension » (dans le logiciel de dessin et dans l'atelier) ; le choix est
conservé dans le pinceau (`dyn_plugin=id/nom` dans `brush.txt`) et fonctionne par-dessus les liens
« entrée → courbe → paramètre ». Dans le pack il peut y avoir seulement des dynamiques, sans
commandes. L'appel coûte une fraction de microseconde ; par trait — une instance propre du bac à
sable (jusqu'à 10 s et 64 Mo) ; après une erreur la dynamique est désactivée jusqu'à la fin du
trait, l'erreur — dans la barre d'état et le journal.

## Ce qu'un plugin ne peut pas faire

Le code s'exécute dans un bac à sable :

- pas d'accès aux fichiers, au réseau, au système, aux autres programmes (`io`, `os`, `debug`,
  `require`, `dofile`, `load` absents) ;
- les tables communes (`math`, `string` …) en lecture seule ;
- mémoire — jusqu'à 256 Mo, temps — jusqu'à 60 secondes, ensuite le plugin est arrêté ;
- chaque lancement — de zéro : le plugin ne stocke rien entre les lancements.

Tout ce qu'un plugin a fait au dessin est annulé (« Édition → Annuler ») : les modifications de
chaque calque — en une étape, un nouveau calque — en une autre.

## Vitesse

Luau est un langage interprété : environ un million de points par seconde via `canvas.map`. Pour des
filtres sur toute la grande toile, c'est des secondes ; les filtres lourds s'écrivent en WebAssembly
(ci-dessous).

## Filtres en WebAssembly

Pour travailler avec chaque point (flous, convolutions, effets personnalisés), une commande peut être
un module WebAssembly — il est compilé à partir de Rust, C, Zig et d'autres langages. Le programme
découpe la zone (sélection ou toute la toile) en carrés 256×256, les traite simultanément dans
plusieurs fils et mélange le résultat avec l'original selon la sélection. Exemple avec le code source
en Rust — [`plugins/examples/wasm-blur/`](../../plugins/examples/wasm-blur/) (flou 1200×900 — environ
0,2 s).

Dans `plugin.txt` :

```
command.0.menu=Mes/Flou
command.0.function=blur        # nom de la fonction dans le module
command.0.wasm=filter.wasm     # fichier du module dans le pack
command.0.margin=32            # marge autour du carré (points voisins), 0..64
command.0.param.0=radius slider 1 32 1 6 Rayon, px
```

Le module exporte :

| Export | Ce que ça fait |
|---|---|
| `memory` | mémoire du module |
| `gs_alloc( octets : u32) -> u32` | allouer de la mémoire ; le programme appelle une fois par fil et y met le carré et les paramètres |
| `nom( pixels : u32, largeur : u32, hauteur : u32, paramètres : u32, nombre : u32)` | traiter le carré sur place : RGBA sur 8 bits sans prémultiplication, ligne par ligne ; paramètres — un tableau f64 dans l'ordre des champs de la commande |

Le carré arrive avec des marges (`margin`) de tous les côtés là où elles existent sur la toile ; on
ne reprend que la partie intérieure — donc le filtre avec voisins ne laisse pas de coutures. Le module
ne doit pas avoir d'importations (aucune fonction du programme, fichiers et réseau), mémoire —
jusqu'à 256 Mo, le nombre d'étapes par carré est limité : un module qui boucle est arrêté.

Compilation de l'exemple en Rust :

```
rustup target add wasm32-unknown-unknown
cargo build --release --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/release/gs_blur.wasm filter.wasm
```

Dans l'atelier : onglet « Extension » → « Ajouter un .wasm… » (ou glissez le fichier `.wasm` dans la
fenêtre) — le module entrera dans le pack à l'enregistrement et à l'exportation ; « ▶ Tester sur
l'image d'exemple » fonctionne aussi pour les filtres en WebAssembly.

## Vérification et mise à jour

- Les plugins se trouvent dans le dossier des réglages, `plugins/` (bouton « Plugins → Ouvrir le
  dossier des extensions »).
- Un pack du dossier `plugins/dev/` remplace l'installé avec le même `id` et est repris à la volée
  quand le fichier-marqueur `plugins/dev/.changed` change ; c'est ainsi que l'atelier GrazySAI
  Studio travaillera avec le plugin.
- Nouvelle version : augmentez `version` et installez le pack une fois de plus — il remplacera le
  précédent.