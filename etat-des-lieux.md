# Snappy × Screenpresso : état des lieux

> Écrit le 24/11/2026 à partir de `screenpresso-bilan.md` (le « bilan »), de l'inventaire du code et d'une étude de faisabilité macOS/Windows.
> **Mise à jour du 24/11/2026 (soir) : les 9 lots sont fusionnés** sur la branche `screenpresso` (voir § 8 Avancement et les nouvelles décisions D27–D41). 315 tests unitaires passent, zéro avertissement (clippy compris), la cible Windows compile.
> Mis à jour à la fin de chaque lot. Branche de travail : `screenpresso`. Le code d'avant les ajouts est sur `main` (commit `809bf81`).

## 1. Résumé

1. Snappy fait déjà le cœur de Screenpresso, et souvent mieux. C'est une application de barre des menus (macOS et Windows 10) avec des raccourcis globaux configurables. Elle capture une zone, l'écran ou la zone précédente sur un écran figé, sur plusieurs écrans. La surcouche détecte les fenêtres et a une loupe, un zoom et une pipette (C).
2. L'éditeur est vectoriel et non destructif (JSON à côté du PNG) : 15 outils, favoris, ombre, flèches courbes, loupe et tampons. Le même moteur (tiny-skia) dessine l'écran et l'export.
3. Ce qui manque le plus :
   - la **fenêtre Espace de travail** et le **clic gauche sur l'icône** (§ 11.6, exigence explicite) ;
   - la **vidéo** ;
   - l'**OCR et le QR** ;
   - la **capture défilante** ;
   - l'**onglet Image** de l'éditeur (recadrer, redimensionner, bordures) ;
   - le **partage** et l'**impression** ;
   - les réglages « Ensuite » et le contenu du presse-papiers.
4. Risques principaux :
   - la capture défilante (algorithme de recalage) ;
   - la vidéo (ScreenCaptureKit, synchronisation, Windows) ;
   - `CGDisplayCreateImage`, déclaré obsolète par Apple : il marche encore sur macOS 26 mais peut disparaître ;
   - les permissions macOS, perdues à chaque build tant que la signature est « ad hoc ».
5. Le choix de l'interface est déjà tranché : egui/eframe, tout en Rust, sans Tauri. Le format des annotations est le JSON existant, étendu par des champs optionnels pour garder la compatibilité.
6. Méthode :
   - un socle commun (13 actions globales, points d'entrée vides), puis 9 lots en parallèle, chacun dans sa copie du dépôt et sur ses propres fichiers ;
   - fusion et vérification sur la branche `screenpresso` ;
   - rien d'existant n'est remplacé sans accord : tout ce qui le demanderait est listé en § 5.
7. Exception assumée : le clic gauche sur l'icône et l'ordre du menu changent, parce que c'est l'exigence explicite du § 11.6. Les entrées propres à Snappy sont conservées.

## 2. Inventaire de l'existant (à ne pas casser)

**Processus.**
- Un seul exécutable :
  - l'agent (barre des menus et raccourcis), dans un processus ;
  - chaque capture, l'éditeur et les réglages, chacun dans son propre processus.
- Communication locale : socket Unix sur macOS, TCP local sur Windows.
- CLI : `--region [--delay N]`, `--screen`, `--previous`, `--edit`, `--settings`, `--export`, `--quit`.

**Icône (avant les ajouts).**
- Clic gauche et clic droit ouvrent le même menu :
  - Capturer une zone, Capturer l'écran, Capturer la zone précédente, Capturer une zone dans N s ;
  - Historique des captures, Images enregistrées, Réglages… ;
  - (Autoriser l'enregistrement de l'écran…) ;
  - Quitter Snappy.
- Compte à rebours affiché à côté de l'icône.

**Après une capture.**

| Mode | Historique | Presse-papiers | Export | Éditeur |
|---|---|---|---|---|
| Zone → Copier (Entrée, ⌘C, double-clic) | oui | oui | – | – |
| Zone → Enregistrer (⌘S) | oui | – | PNG dans `~/Pictures/Snappy` | – |
| Zone → Annoter (E) | oui | – | – | oui |
| Écran | oui | oui | – | oui |
| Zone précédente | oui | oui | – | – (silencieux) |

- Historique : `~/Library/Application Support/Snappy/captures/snappy-AAAA-MM-JJ-HHMMSS.png` + `.json`.
- Raccourcis par défaut :
  - macOS : ⇧⌘2 zone, ⇧⌘1 écran, ⌥⇧⌘2 zone précédente ;
  - Windows : Impr. écran, Ctrl+Alt+Maj+Impr. écran, Maj+Impr. écran.

**Surcouche.**
- Touches : C copie la couleur, M curseur, H aide, 0 zoom 1:1, flèches (Maj ×10) déplacent la sélection, Entrée/⌘C/double-clic copie, ⌘S, E, Échap.
- Souris : clic sur une fenêtre pour la sélectionner ; clic sur le bord haut ou le bureau pour l'écran entier.
- Molette ou pincement : zoom jusqu'à ×12. Loupe 15 × 15.

**Éditeur.**
- Outils et touches : V A L R O H F B X P T U N M K.
- Palette de 8 couleurs + hexadécimal + pipette (Alt+clic). Tailles S/M/L (1/2/3).
- Flèches simple, double, grosse, connecteur, courbe. Rectangle arrondi ou plein. Texte encadré. Bulle avec pointe. Pastille avec pointe. Loupe ×2/3/4. 14 tampons. Ombre.
- Favoris ★ (8). ⌘Z/⌘⇧Z, ⌘D, ⌘], ⌘[, Suppr. ⌘C copie l'image, ⌘S enregistre.
- Le JSON est réécrit à chaque modification.

**Réglages.** Raccourcis (enregistreur, suspension pendant la saisie), curseur inclus, délai 1–10 s, dossier d'enregistrement.

**Fichiers.** `config.json`, `editor.json`, `last_region.json`, `<capture>.json`. Tous sont lus avec des valeurs par défaut pour rester compatibles. Il y a un test de compatibilité des anciens JSON.

## 3. Tableau des écarts

Statut avant les ajouts : **existe** / **partiel** / **absent** / **différent**. La colonne Lot indique qui le prend en charge (A–I, voir § 6). Taille : S < 1 j, M 1–3 j, L > 3 j.

### Capture (§ 3, 13.5)

| Fonction | § | Statut | Emplacement | Lot | Taille |
|---|---|---|---|---|---|
| Écran figé multi-écrans, détection de fenêtre | 3.1 | existe | overlay.rs, capture/ | – | – |
| Détection des sous-éléments (boutons, panneaux) | 3.1 | absent | – | décision D10 | M |
| Loupe + dimensions, zoom molette | 3.1 | existe | overlay.rs | – | – |
| Flèches au pixel | 3.1 | existe (déplacement de la sélection) | overlay.rs | – | – |
| `F` écran entier | 3.1 | absent | overlay.rs | C | S |
| `M` curseur | 3.1 | existe | overlay.rs | – | – |
| `O` pipette, bascule hexadécimal/décimal | 3.1, 8 | partiel (C copie l'hexadécimal) | overlay.rs | C | S |
| `P` imprimer, `W` filigrane pendant la capture | 3.1 | absent | – | décision D9 | S |
| Réticules gris | 13.5 | différent (repères en croix) | overlay.rs | C (option) | S |
| Capture immédiate au relâchement | 13.5 | différent (barre d'actions) | overlay.rs | décision D8 | S |
| Tous les écrans en une image | 3.2 | absent | capture_modes.rs | C | S |
| Fenêtre active | 3.2 | absent | capture_modes.rs | C | S |
| Capture différée | 3.2 | existe (menu) ; raccourci ajouté au socle | agent | socle | – |
| Capture avec défilement | 3.3 | absent | scroll/ | D | L |
| Contexte (appli, titre) enregistré | 3.1 | absent | history.rs Doc | C + B (réglage) | S |
| Masquer les icônes du bureau | 3.1 | absent | – | décision D11 | M |
| HDR / JXR | 3.1 | absent | – | non prévu (Windows) | – |
| Floutage auto des données sensibles | 3.1 | absent | vision/ | G (détection) ; éditeur à brancher | M |
| Ligne de commande | 3.5 | partiel | main.rs | socle + lots | S |

### Éditeur (§ 4, 13.1, 13.2)

| Fonction | § | Statut | Emplacement | Lot | Taille |
|---|---|---|---|---|---|
| Flèche (styles, ombre) | 4.2 | existe | model/render | – | – |
| Opacité, trait pointillé ou tiret-point | 13.2 | absent | model/render | E | S |
| Rectangle et ellipse : remplissage extérieur, flou extérieur | 13.2 | partiel (outil Projecteur) | model/render | E | S |
| Texte : gras, italique, souligné, alignement, halo | 4.2 | absent (texte encadré seulement) | render.rs | E | M |
| Choix de la police système | 13.2 | fait (29/11/2026, § 14) | fonts.rs | décision D14 | M |
| Bulle : 3 types | 13.2 | partiel (avec pointe) | model | E | S |
| Numéro : formats 1/A/i, départ, connecteurs, renumérotation | 4.2 | partiel (pastille + pointe) | model | E | M |
| Surligneur, main levée, loupe | 4.2 | existe | – | – | – |
| Polygone | 4.2 | absent | tools/model | E | M |
| Accolades | 4.2 | absent | tools/model | E | S |
| Tampons par catégories, mes tampons, insertion d'image | 13.2 | partiel (14 tampons) | model/render | E | M |
| Sélection multiple, alignement, distribution | 4.2 | absent | editor/mod.rs | E | M |
| Couper, copier, coller des objets | 4.2 | absent | editor | E | S |
| Préréglages par outil | 13.2 | différent (favoris globaux) | prefs.rs | E (en plus) | M |
| Poignée de rotation | 13.2 | absent | – | décision D13 | M |
| Fenêtre d'options flottante | 13.2 | différent (barre d'options) | bars.rs | décision D13 | – |
| Valider, image précédente/suivante, ⌘O, supprimer l'image, propriétés, plein écran | 13.1 | absent | editor | E | M |
| Recadrer, rotation | 4.3 | absent | effects.rs | F | M |
| Couper une bande (6 modes) | 13.1 | absent | effects.rs | F | M |
| Redimensionner, DPI | 13.1 | absent | effects.rs | F | S |
| Zone de travail (canevas fixe ou automatique) | 13.1 | absent | effects.rs | F | M |
| Bordure et effets (déchiré, reflet, ombre, rotation, N&B) | 13.1 | absent | effects.rs | F | M |
| Changer l'image principale | 13.1 | absent | effects | F | S |
| Supprimer l'arrière-plan (IA locale) | 4.3 | absent | vision/ | G (fonction) ; éditeur à brancher | S |
| Retouche par IA distante (Gemini) | 4.3 | absent | – | décision D22 | M |
| Imprimer | 13.1 | absent | share/ | I | S |

### Vidéo (§ 5, 13.5)

| Fonction | § | Statut | Lot | Taille |
|---|---|---|---|---|
| Enregistrement d'une zone en MP4 (macOS 15+, ScreenCaptureKit) | 5.1–5.2 | absent | H | L |
| Barre vidéo : tailles, micro, son système, chrono, pause, refaire | 5.1, 13.5 | absent | H | M |
| Compte à rebours, arrêt automatique | 5.1 | absent | H | S |
| Surlignage du curseur et des clics | 5.4 | absent | H (si le temps le permet) | S |
| Webcam | 5.5 | absent | décision D19 | M |
| Lecteur : découpe, image courante, muet, vitesse, export GIF | 5.7 | absent | H | M |
| Sous-titres, chapitres, normalisation, réduction de bruit | 5.3, 5.7 | absent | décision D19 | L |
| Vidéo sous Windows | 5.2 | absent | décision D17 | L |

### Espace de travail, export, partage (§ 6, 7, 13.3)

| Fonction | § | Statut | Lot | Taille |
|---|---|---|---|---|
| Clic gauche → Espace de travail, clic droit → menu Screenpresso | 11.6 | différent | A | M |
| Fenêtre : vignettes, recherche, filtres de type et de date, tri, taille | 6.1, 13.3 | absent (le menu ouvre le dossier) | A | L |
| Plusieurs espaces de travail | 6.2 | absent | A | M |
| Menu contextuel : ouvrir, Finder, aperçu, enregistrer sous, copier le chemin, renommer, corbeille, fusionner, propriétés | 6.3 | absent | A | M |
| Glisser-déposer sortant et entrant | 6.1 | absent | A | M |
| Toujours devant, fermeture automatique, mémoriser la position | 13.3 | absent | A | S |
| Formats d'export (JPEG, WebP, BMP, TIFF, GIF) | 6.3, 9.1 | absent (PNG seulement) | A (enregistrer sous) + B (format par défaut) | S |
| Feuille de partage macOS, e-mail avec pièce jointe | 7.2 | absent | I | S |
| Services en ligne (S3, Drive, Dropbox, OneDrive, Imgur…) | 7.2 | absent | décision D20 | L |
| Générateur de documents PDF, HTML, GIF | 7.3 | absent | I | M |
| DOCX | 7.3 | absent | décision D21 | M |

### Fonctions annexes et réglages (§ 8, 9, 13.4, 14)

| Fonction | § | Statut | Lot | Taille |
|---|---|---|---|---|
| OCR « Copier le texte » + fenêtre de résultat | 8 | absent | G | S (Mac) / M (Windows) |
| QR et codes-barres | 8 | absent | G | S |
| Pipette autonome | 8 | partiel (C dans la surcouche) | C | S |
| Filigrane | 8 | absent | B | S |
| Aperçu rapide (3 dernières captures) | 8 | absent | A (aperçu Espace) | S |
| Réglage « Ensuite » (espace de travail, éditeur, info-bulle, rien) | 9.1, 11.6 | absent | B | S |
| Contenu du presse-papiers (image, chemin, les deux, rien) | 9.1 | absent | B | S |
| Format et nom de fichier (date, numérotation, modèle) | 9.1–9.2 | absent | B | S |
| Démarrer avec la session | 9.1 | absent | B | S |
| Onglet Vidéo des réglages | 13.4 | absent | B | S |
| Raccourcis pour toutes les actions + restaurer les défauts | 13.4 | partiel (3 actions) | socle + B | S |
| Exporter, importer, réinitialiser les réglages | 9.1 | absent | B | S |
| Centre Android, extension Chrome, stratégies, mises à jour, langues, licence PRO | 8, 9.4, 10 | absent | décision D24 | – |

## 4. Points où Snappy diffère de Screenpresso

| Point | Snappy | Screenpresso | Proposition |
|---|---|---|---|
| Après la sélection | barre Copier / Enregistrer / Annoter | capture immédiate puis action « Ensuite » | **garder**, option « capture immédiate » (D8) |
| Après une capture | selon le mode (voir § 2) | ouvre l'espace de travail | **garder par défaut** ; réglage « Ensuite » avec les choix Screenpresso (lot B) |
| Presse-papiers | seulement sur Copier, Écran et Zone précédente | toujours, image et chemin | **garder** ; réglage « Copier dans le presse-papiers » (lot B) |
| Emplacement des captures | `~/Library/Application Support/Snappy/captures` | `~/Pictures/Screenpresso` | **garder** (D3) |
| Barre d'outils de l'éditeur | en haut, avec une barre d'options | à gauche, fenêtre d'options flottante | **garder** (D12, D13) |
| Préréglages | favoris globaux (8) | palette numérotée par outil | **garder les favoris** et ajouter les préréglages par outil (lot E) |
| Pipette dans la surcouche | `C` copie l'hexadécimal | `O` pipette, `H` hexadécimal/décimal | **garder C** ; ajouter O, et D pour le décimal (H sert déjà à l'aide) |
| Raccourcis macOS | ⇧⌘2 / ⇧⌘1 / ⌥⇧⌘2 | `⌃⇧1…` suggérés par le bilan | **garder** ; nouvelles actions : `⌃⇧5`, `⌃⇧6`, `⌃⇧W` (D5, § 15) |
| Libellés du menu | « zone » | « région » | **garder « zone »** (D1) |
| Moteur de capture macOS | CoreGraphics (obsolète, marche encore) | GPU | **ScreenCaptureKit** depuis le 29/11/2026, CoreGraphics en secours (D7, § 15) |

## 5. Décisions à prendre

Classées par domaine. Les plus bloquantes sont en tête. « Bloque » indique ce qui attend la réponse. Tant qu'il n'y a pas de réponse, c'est la recommandation qui est appliquée quand elle ne touche pas à l'existant.

### Application, icône, espace de travail

- **D1 · Menu de l'icône : garder les libellés et les entrées propres à Snappy ?**
  - Contexte : le § 11.6 demande le contenu et l'ordre de Screenpresso. Snappy dit « zone », pas « région », et a en plus « Historique des captures » et « Images enregistrées ».
  - Options :
    - a) ordre Screenpresso, libellés Snappy, entrées en plus gardées ;
    - b) libellés Screenpresso à l'identique ;
    - c) retirer les entrées en plus.
  - **Reco : a)** (appliquée).
  - Bloque : rien.
- **D2 · Fenêtre Espace de travail : « toujours devant » et « fermeture automatique après 3 s » cochés par défaut, comme dans Screenpresso ?**
  - Contexte : c'est une fonction nouvelle, sans comportement existant à préserver.
  - Options : a) oui (Screenpresso) ; b) non ; c) seulement « toujours devant ».
  - **Reco : a)**. Les deux cases sont dans le menu ▼ de la fenêtre.
  - Bloque : rien (modifiable ensuite).
- **D3 · L'espace de travail montre l'historique actuel (`Application Support/Snappy/captures`) ou faut-il déplacer les captures vers `~/Pictures/Snappy` comme Screenpresso ?**
  - Options : a) garder l'emplacement actuel ; b) migrer (remplacement : à faire seulement avec ton accord) ; c) réglage « dossier de travail ».
  - **Reco : a)**, puis c) plus tard.
  - Bloque : la synchronisation cloud d'un espace.
- **D4 · Plusieurs espaces : la nouvelle capture va-t-elle dans l'espace sélectionné ?**
  - Contexte : aujourd'hui tout va à la racine de l'historique.
  - Options : a) toujours à la racine (actuel) ; b) dans l'espace sélectionné (Screenpresso) ; c) réglage.
  - **Reco : c)**, avec a) par défaut.
  - Bloque : la finition des espaces.
- **D5 · Raccourcis macOS par défaut des nouvelles actions (espace de travail, vidéo, OCR, défilement…)**
  - Contexte : aucun par défaut aujourd'hui. Le bilan suggère `⌃⇧W`, `⌃⇧5`, `⌃⇧6`…
  - Options :
    - a) aucun, chacun les choisit dans les réglages ;
    - b) la série `⌃⇧` du bilan pour les **nouvelles** actions seulement ;
    - c) migrer aussi les 3 raccourcis existants vers `⌃⇧` (remplacement).
  - **Reco : b)**.
  - Bloque : rien (a) est appliqué en attendant).
  - **Tranché le 29/11/2026 : b)** (voir § 15).
- **D6 · Raccourcis Windows par défaut des nouvelles actions : ceux de Screenpresso ?**
  - Raccourcis : Alt+Impr. écran fenêtre, Ctrl+Impr. écran vidéo, Ctrl+Maj+Impr. écran zone vidéo, Win+Maj+Impr. écran défilement, Win+Impr. écran espace de travail.
  - **Reco : oui** : ce sont tes habitudes au travail.
  - Bloque : rien.
  - **Tranché le 29/11/2026 : oui** (voir § 15).
- **D25 · Signature de l'app macOS**
  - Contexte : la signature « ad hoc » fait perdre les autorisations (Enregistrement de l'écran, Micro, Accessibilité) à chaque nouveau build.
  - Options : a) certificat « Apple Development » gratuit, stable ; b) Developer ID + notarisation (99 $/an, pour distribuer) ; c) rester en ad hoc.
  - **Reco : a)** dès maintenant. Je ne touche pas à la signature sans ton accord.
  - Bloque : les tests vidéo, micro et défilement automatique dans le .app.

### Capture

- **D7 · Moteur de capture macOS : passer de `CGDisplayCreateImage` (obsolète depuis macOS 15, fonctionne encore) à ScreenCaptureKit (`SCScreenshotManager`) ?**
  - Options : a) migrer maintenant ; b) migrer plus tard dans un lot dédié, avec mesure de la vitesse ; c) ne rien faire.
  - **Reco : b)**.
  - **Tranché le 29/11/2026 : migré, vitesse mesurée** (voir § 15).
  - Bloque : D11, le HDR, l'exclusion propre des fenêtres.
- **D8 · Option « capture immédiate au relâchement » (Screenpresso) en plus de la barre d'actions de Snappy ?**
  - **Reco : oui, désactivée par défaut**.
  - Bloque : rien.
- **D9 · Ajouter `P` (imprimer) et `W` (filigrane) pendant la sélection ?**
  - **Reco : oui** (ajouts).
  - Bloque : rien.
- **D10 · Détection des sous-éléments de fenêtre (boutons, panneaux) via l'Accessibilité ?**
  - Contexte : demande la permission Accessibilité.
  - **Reco : plus tard, en option**.
- **D11 · Masquer les icônes du bureau pendant la capture ?**
  - Contexte : nécessite ScreenCaptureKit (D7).
  - **Reco : avec D7**.

### Éditeur

- **D12 · Barre d'outils en haut (Snappy) ou à gauche (Screenpresso) ?**
  - **Reco : garder en haut**, éventuellement une option plus tard.
  - **Réglé le 27/11/2026** : en haut par défaut, à gauche ou à droite en option (§ 13).
- **D13 · Poignée de rotation des objets et fenêtre d'options flottante ?**
  - **Reco** : rotation plus tard (M) ; garder la barre d'options (pas de fenêtre flottante).
  - **En partie réglé** : la fenêtre flottante existe (« Options de dessin », § 11). Reste ouvert : la rotation.
- **D14 · Choix de la police du texte parmi les polices système ?**
  - Contexte : ajoute une dépendance (`fontdb`) et du rendu.
  - **Reco : plus tard**, si tu en as l'usage.
  - **Tranché le 29/11/2026 : oui, polices de l'ordinateur** (voir § 14).
- **D15 · ⌘C/⌘V dans l'éditeur**
  - Contexte : ⌘C copie l'image aujourd'hui.
  - **Reco** : couper, copier et coller les **objets** par le menu contextuel ; ⌘V colle une image du presse-papiers (ajout). Ne rien changer à ⌘C.

### Vidéo

- **D17 · Vidéo sous Windows**
  - Options :
    - a) `windows-capture` (Windows.Graphics.Capture + Media Foundation, MIT) ; sous Windows 10, une bordure jaune est imposée par le système ;
    - b) ffmpeg à côté (30–100 Mo) ;
    - c) macOS seulement.
  - **Reco : a)** dans un lot suivant.
- **D18 · Version minimale de macOS**
  - Contexte : l'écriture directe en MP4 (`SCRecordingOutput`) exige macOS 15 ; le bundle déclare 14.
  - Options : a) vidéo disponible à partir de 15, message sur 14 ; b) passer le minimum à 15 ; c) écrire via AVAssetWriter (compatible 13+, plus de code).
  - **Reco : a)**.
- **D19 · Quelles fonctions vidéo avancées ?**
  - Liste : webcam ronde (permission Caméra), sous-titres automatiques (whisper, modèle de 75 à 500 Mo), chapitres, normalisation du son, réduction de bruit.
  - **Reco** : webcam d'abord ; sous-titres plus tard.

### Partage, IA

- **D20 · Services en ligne : lesquels ?**
  - Candidats : S3 (lien présigné), SFTP, Google Drive, Dropbox, OneDrive, Imgur, Linear. Il faut des comptes, OAuth et le Trousseau.
  - **Reco** : feuille de partage macOS d'abord (faite), puis S3 et Google Drive si tu les utilises.
- **D21 · Générateur de documents : DOCX nécessaire, ou PDF + HTML suffisent ?**
  - **Reco : PDF + HTML**.
- **D22 · IA : retouche d'image (Gemini, OpenAI, Claude…) et traduction de l'OCR (DeepL, Google) ?**
  - Contexte : envoie tes captures à un service externe avec ta clé.
  - Options : a) rien ; b) Claude API avec ta clé, interrupteur global « pas d'IA » ; c) Gemini comme Screenpresso.
  - **Reco : a)** par défaut, b) si tu le veux.
- **D23 · OCR sous Windows**
  - Contexte : Windows.Media.Ocr via la crate `windows`, plus lourde à compiler. Exige le pack de langue.
  - **Reco : oui**.

### Hors sujet sur Mac, ou plus tard

- **D24 · Ce qu'on ne fait pas, ou plus tard**
  - Liste : Centre Android (ADB), extension Chrome, stratégies d'entreprise et MDM, mises à jour automatiques (Sparkle), 22 langues, licence PRO, HDR/JXR.
  - **Reco** :
    - rien de tout ça pour l'instant ;
    - Android via ADB est facile (S) si tu t'en sers ;
    - interface en français seulement.
- **D26 · Format des préréglages et des réglages**
  - Contexte : le bilan suggère TOML.
  - **Reco** : garder le JSON actuel (`config.json`, `editor.json`, `workspace.json`), compatible avec les anciennes versions.

## 6. Découpage en lots

**Fait** : socle commun.
- 13 actions avec raccourcis ;
- points d'entrée `workspace`, `vision`, `video`, `scroll`, `capture_modes` ;
- contrat `overlay::pick`.

**En cours, en parallèle.** Chaque lot travaille dans sa copie du dépôt et sur ses propres fichiers.

| Lot | Contenu | Fichiers |
|---|---|---|
| A | Icône (clic gauche, clic droit, menu) + fenêtre Espace de travail | agent/tray.rs, agent/mod.rs, workspace/, files.rs |
| B | Réglages (onglets), « Ensuite », presse-papiers, formats, noms, démarrage, filigrane, réglages vidéo | config.rs, settings/, agent/hotkeys.rs, history.rs, main.rs |
| C | Surcouche : `pick`, F, pipette O/D, tous les écrans, fenêtre active, contexte, réticules | overlay.rs, capture/, platform.rs, capture_modes.rs |
| D | Capture avec défilement | scroll/ |
| E | Éditeur : annotations (opacité, pointillés, texte, numéros, polygone, accolades, tampons, multisélection, préréglages, barre « Valider »…) | model.rs, render.rs, editor/ |
| F | Éditeur : onglet Image (recadrer, couper une bande, redimensionner, canevas, bordures, changer l'image) | effects.rs, editor/image_tab.rs |
| G | Vision : OCR, QR, détourage, données sensibles | vision/ |
| H | Vidéo macOS : enregistrement, barre, lecteur, export GIF | video/ |
| I | Partage macOS, impression, générateur PDF/HTML/GIF | share/ |

**Ensuite, selon tes réponses :**
1. Branchements entre lots : l'OCR et le floutage dans l'éditeur, « Publier » dans l'espace de travail, l'arrêt vidéo par raccourci.
2. Migration ScreenCaptureKit (D7, D11).
3. Vidéo 2 : webcam, Windows, sous-titres (D17, D19).
4. Services en ligne (D20).
5. IA (D22).
6. Sous-éléments d'interface (D10).

## 7. Ce que je n'ai pas pu vérifier

- La capture Windows sur un vrai PC (jamais essayée ; seulement compilée et lancée sous Wine), et le multi-écrans réel.
- Les écrans d'échelles différentes, les Spaces et les applications en plein écran.
- Les permissions TCC du .app après chaque build (signature ad hoc), le micro et l'Accessibilité.
- Le comportement de Screenpresso pour la capture défilante, la webcam et les sous-titres (non observés, § 13.6).


## 8. Avancement (fin des lots du 24/11/2026)

Tout ce qui suit est **fusionné et compilé** (macOS + Windows), couvert par des tests unitaires quand c'est de la logique pure. **Rien n'a encore été essayé à la souris** : l'écran du Mac était verrouillé ou sans autorisation pendant les essais des agents. C'est la première chose à vérifier (§ 9).

| Lot | Statut | Ce qui est fait | Limites connues |
|---|---|---|---|
| Socle | fait | 13 actions avec raccourci (aucun raccourci par défaut pour les nouvelles), `--capture <action>` | – |
| A · Icône + Espace de travail | fait | Clic gauche → fenêtre (second clic la ferme), clic droit → menu dans l'ordre Screenpresso avec icônes de couleur et raccourcis ; fenêtre 893 × 591 : vignettes annotées en cache, recherche, filtres type/date, tri, taille des vignettes, espaces de travail (sous-dossiers), menu contextuel complet, Corbeille récupérable, renommer, déplacer, fusionner, enregistrer sous (6 formats), aperçu rapide, glisser vers le Finder/Mail, dépôt de fichiers, toujours devant, fermeture auto, **Publier** (partage, courriel, impression, document) | Windows : pas de glisser sortant ; vignettes vidéo seulement sur Mac |
| B · Réglages + après capture | fait | Onglets Général / Capture / Vidéo / Raccourcis / Avancé ; « Ensuite » (Snappy par défaut, espace de travail, éditeur, notification, rien) ; presse-papiers (image, chemin, les deux, rien) ; format (PNG par défaut, JPEG, BMP, TIFF, GIF, WebP) ; nom (date, numéro, modèle avec jetons) ; démarrer avec la session ; filigrane ; réglages vidéo ; export/import/réinitialisation | Démarrage avec la session : seulement depuis Snappy.app |
| C · Capture | fait | `pick` pour OCR/QR/vidéo/défilement, F écran entier, O pipette, D hexadécimal/décimal, tous les écrans, fenêtre active, pipette seule, contexte (appli, titre) si activé, réticules (option) | Fenêtre active = découpe de l'écran figé (pas de coins transparents) |
| D · Défilement | fait | Séance en direct ~15 i/s, assemblage vertical et horizontal robuste aux en-têtes/pieds fixes, aller-retour, aperçu, Terminé/Recommencer/Annuler, défilement automatique en option | Pas de 2D (cartes) ; pas de cadre affiché autour de la zone |
| E · Éditeur, annotations | fait | Opacité, pointillés, extérieur assombri/flou, texte gras/italique/souligné/aligné/halo, 3 bulles, pastilles 1/A/i + liens + renumérotation, polygone (G), accolade (J), tampons Souris/Texte/Mes tampons, images insérées (glisser, coller, menu), multisélection + aligner/répartir, couper/copier/coller d'annotations (⌘X/⌘V), préréglages par outil (en plus des favoris), barre de titre (‹ ›, Valider, Propriétés, Ouvrir, Supprimer l'image, plein écran), curseur de zoom | Voir D27, D29, D30 |
| F · Éditeur, image | fait | Recadrer, pivoter (⌘R), miroirs, couper une bande (6 modes), redimensionner (5 modes, DPI), zone de travail fixe/auto, bordure et effets avec aperçu (bord, coins, déchiré, N&B, reflet, ombre, rotation), changer l'image principale — tout non destructif | Effets visibles à l'export, pas sur le canevas |
| G · Vision | fait | OCR (Vision / Windows.Media.Ocr), QR + codes-barres, détourage (macOS 14+), données sensibles (courriels, cartes avec Luhn, IBAN, IP, clés d'API, téléphones) ; branchés dans l'éditeur (menu « … ») | Windows : pas de détourage, QR seulement |
| H · Vidéo | fait (macOS 15+) | Zone → MP4 H.264 (ScreenCaptureKit), barre (micro, son système, tailles, pause, refaire, chrono), compte à rebours, arrêt auto, clics mis en évidence, lecteur (découpe, vitesse, muet, image courante, GIF) ; le raccourci vidéo arrête l'enregistrement en cours | **Jamais essayé en vrai** (écran verrouillé) ; pas de webcam, sous-titres, halo du curseur ; rien sous Windows |
| I · Partage | fait | Feuille de partage macOS, courriel avec pièce jointe, impression, générateur PDF/HTML/GIF | Windows : partage = afficher dans l'Explorateur |
| Branchements | fait | Publier (espace de travail), OCR/flou/détourage/partage (éditeur), Ensuite → espace de travail via l'agent, réglages capture/contexte/vidéo reliés, un seul aplatissement des captures pour tout | – |

**Ce qui a été touché dans l'existant** (en plus des ajouts) :
- le clic gauche de l'icône et l'ordre du menu (§ 11.6, demandé) ;
- la fenêtre des réglages réorganisée en onglets (toutes les sections d'origine gardées, elle s'ouvre toujours sur Raccourcis) ;
- deux gestes de l'outil Sélection de l'éditeur (voir **D27**) ;
- `Alt+⌫` supprimait déjà l'annotation : inchangé.

**À savoir** : un test du lot A a mis deux fichiers d'essai vides dans ta Corbeille (`snappy-essai-corbeille.png` et `.json`). Tu peux les supprimer.

## 9. Nouvelles décisions (remontées par les lots)

- **D27 · Éditeur, outil Sélection : deux gestes ont changé de sens.** Maj+clic ajoute/retire de la sélection (avant : sélection simple) et glisser dans le vide trace un rectangle de sélection (avant : désélectionnait). Options : a) garder (comme la plupart des éditeurs) ; b) revenir à l'ancien comportement et mettre la multisélection derrière ⌘+clic. **Reco : a)**, mais c'est un changement de l'existant : à toi de dire. **Tranché le 29/11/2026 : on garde.**
- **D28 · Icônes manquantes** (polygone, accolade, souris, vidéo, QR, OCR, défilement…) : il faut régénérer la police Lucide (télécharger `lucide-static` sur npm + fontTools). En attendant, icônes voisines ou texte. **Reco : oui**, une seule régénération.
- **D29 · ⌘+ / ⌘− pour la taille du texte** : egui s'en sert pour zoomer toute l'interface ; boutons A− / A+ à la place. **Reco : garder.**
- **D30 · Plein écran de l'éditeur** : F11 est pris par macOS (« Afficher le bureau »). Ajouter ⌃⌘F ? **Reco : oui.**
- **D31 · ⌘Z et les retouches d'image** (recadrage, rotation…) : aujourd'hui « Annuler la dernière retouche » à part. **Reco : les mettre dans ⌘Z.** **Tranché le 29/11/2026 : oui, fait (§ 15).**
- **D32 · « Changer l'image principale »** garde le chemin du fichier choisi. **Reco : copier le fichier dans `<capture>.assets/`.**
- **D33 · Espace de travail : tri** du plus ancien au plus récent (Screenpresso) ou le plus récent en haut ? Et fermeture de la fenêtre quand on ouvre l'éditeur (Screenpresso) ? **Reco : récent en haut ; garder la fermeture.**
- **D34 · Vidéo : le raccourci** démarre/arrête (Screenpresso : pause/reprise). Mémoriser les cases Micro / Son système de la barre ? **Reco : garder démarrer/arrêter ; mémoriser.**
- **D35 · Vidéo sous macOS 14** : pas de vidéo (SCRecordingOutput exige 15). Voir D18.
- **D36 · `snappy --export x.jpg`** écrit du PNG : choisir le format d'après l'extension ? **Reco : oui.** **Tranché le 29/11/2026 : oui, fait (§ 15).**
- **D37 · Notification « Capture enregistrée »** passe par osascript et s'affiche au nom de « Éditeur de script ». Faire une vraie notification (UserNotifications, demande d'autorisation) ? **Reco : oui, plus tard.**
- **D38 · Cadre en pointillés** autour de la zone pendant la capture défilante (comme la vidéo). **Reco : oui, petit lot.**
- **D39 · Données sensibles** : inclure les empreintes hexadécimales (hash de commit) ? **Reco : non.**
- **D40 · Windows** : glisser-déposer sortant (OLE), feuille de partage, courriel MAPI, vidéo (`windows-capture`), détourage. **Reco : vidéo d'abord (D17), le reste si besoin.**
- **D41 · « Afficher l'espace de travail après une capture »** (§ 11.6) : c'est le choix « Ensuite → Ouvrir l'espace de travail » de l'onglet Capture, désactivé par défaut. Te convient-il sous cette forme ?

## 10. Changements demandés après essai (24/11/2026, soir)

- **Éditeur : enregistrement à la demande** (demande du propriétaire, remplace l'enregistrement automatique). Les annotations ne sont plus écrites dans la capture à chaque modification. « Valider » enregistre ; à la fermeture (ou avant d'ouvrir une autre image) Snappy demande : **Enregistrer** (sur la capture), **Enregistrer une copie** (`<nom>-copie.png` à côté, l'originale ne change pas), **Ne pas enregistrer**, **Annuler**. La barre de titre indique « modifié, non enregistré ». Partager / Imprimer / Document publient l'état affiché sans toucher à la capture.
- **Fenêtres dans le Dock et ⌘Tab** tant qu'elles sont ouvertes : éditeur, réglages, lecteur vidéo, générateur de documents, résultat OCR/QR. L'agent reste dans la barre des menus ; l'espace de travail reste un panneau sous l'icône.
- **Flèches, pastilles, bulles** : on appuie sur ce qu'on montre et on glisse vers le départ.
- **Snappy rouvert depuis le Finder** alors qu'il tourne : l'espace de travail s'affiche.
- **Aperçus rendus** (préréglages, favoris, variantes) et **panneau de tampons** (Classique en couleur, Réactions, Souris, Texte, Mes tampons).
- Note : l'icône de la barre des menus était masquée par **Ice** (gestionnaire de barre des menus) : la déplacer dans sa section visible.

## 11. Poignées de cadre et options de dessin (26/11/2026)

- **8 poignées carrées** autour de la forme sélectionnée (coins et milieux), comme Screenpresso : rectangles, ellipses, surligneur, projecteur, flou, pixelisation, accolades, images, crayon, textes, tampons. Les bords n'étirent que dans un sens ; textes, tampons et images gardent leurs proportions (taille de police ou du tampon), ⇧ les garde pour toutes les formes. Les flèches, lignes, polygones, bulles, pastilles et loupes gardent leurs poignées rondes.
- Les 4 poignées rondes des coins des rectangles (et des formes de la même famille) sont remplacées par ces carrés (demande du propriétaire).
- **Carré orange en haut à droite** : un clic ouvre **« Options de dessin »** à côté de la forme : couleur, opacité, épaisseur, taille du texte ou du tampon, coins arrondis (en pixels), puis les options de la barre pour cette forme (plein, ombre, type de trait…). Sur une forme à cadre, le carré est aussi la poignée du coin : un glisser l'étire. Un clic ailleurs sur l'image ferme la fenêtre.
- **D42 · Changer la couleur ne remet plus la taille à S / M / L.** Avant, toute retouche du style d'une annotation sélectionnée (couleur, ombre…) lui redonnait l'épaisseur et la taille de S / M / L. Désormais seule la taille change quand on clique S, M ou L (ou 1, 2, 3) ou qu'on tire le curseur des tampons ; sinon l'annotation garde sa taille (indispensable pour qu'une forme étirée ou réglée au pixel le reste). **Reco : garder** ; à toi de dire si tu préfères l'ancien comportement. **Tranché le 29/11/2026 : on garde** (la taille ne change plus avec la couleur).
- **Remplissage de -100 % à 100 %** (rectangles, ellipses, polygones), dans « Options de dessin » : vers la droite l'intérieur se remplit de la couleur de la forme, de plus en plus opaque ; vers la gauche c'est tout l'extérieur qui se remplit (à -100 %, tout est couvert sauf la forme). Le bouton « Plein » de la barre reste et remet le curseur à plein ou vide. Les anciens fichiers « pleins » restent pleins.
- **Cotes** (5e et 6e formes de flèche), toujours droites, avec **lignes de rappel** fines aux deux bouts : « cote » ↔ (pointes vers l'extérieur) et « cote par l'extérieur » →← (pointes vers l'intérieur, trait qui dépasse). La poignée du milieu règle la longueur des rappels et leur côté. La « Double pointe » existante ne change pas (elle se courbe et n'a pas de rappels).

## 12. Cotes réglables bout par bout, grandes barres (27/11/2026)

- **Cotes : une poignée par élément.** En plus des deux bouts et du milieu, chaque ligne de rappel a une poignée à son extrémité (sa longueur et son côté, indépendamment de l'autre), et la cote par l'extérieur a une poignée au bout de chaque dépassement du trait (jamais plus court que la pointe). La poignée du milieu, une fois un rappel réglé seul, décale les deux ensemble en gardant leur écart ; avant cela elle fait exactement ce qu'elle faisait. Les cotes déjà enregistrées s'ouvrent à l'identique et une cote sans réglage bout par bout s'enregistre comme avant.
- **D43 · Barres d'outils et d'options plus grandes** (demande du propriétaire) : icônes, vignettes et pastilles ×1,3, textes un peu plus grands, plus d'air. Sur une fenêtre étroite, la barre d'options passe plus tôt sur deux lignes. L'ancienne taille reste disponible : ⚙ de la barre de titre → « Barres d'outils : Compactes ». **Reco : grandes par défaut**, comme demandé ; dis-moi si tu préfères l'inverse ou une autre taille. **Tranché le 29/11/2026 : grandes barres par défaut.**

## 13. Retours de la vidéo du 26/11/2026 (27/11/2026)

- **Bug corrigé · l'image ne suivait pas les curseurs d'« Options de dessin »** (taille, opacité…) : le rendu n'était refait qu'au mouvement de souris suivant, d'où un tampon qui restait minuscule à « 720 px » puis grandissait à « 8 px ». L'éditeur se redessine désormais dès qu'une retouche attend son rendu (fin d'un glissement comprise : un tampon étiré ne disparaît plus au relâchement).
- **Bug corrigé · le curseur « Taille » s'emballait** : la fenêtre suivait le coin de la forme, qui bougeait avec la taille, et le curseur glissait sous la souris. Elle reste immobile tant qu'on tire un de ses curseurs (relâchement compris), puis se replace à côté de la forme.
- **Bug corrigé · tampon étiré dessiné comme un rectangle arrondi** pendant le glissement (et image insérée comme un cadre gris) : on voit maintenant le vrai tampon, rendu à la taille de l'écran.
- **Bug corrigé · la pipette chevauchait le curseur d'opacité** dans « Options de dessin » : la ligne Couleur ne passe plus à la ligne.
- **D44 · Échap revient à l'outil Sélection** (demande du propriétaire). Échap arrête toujours la pipette en premier, ferme une fenêtre flottante ouverte (options de dessin, préréglages, tampons) sans rien d'autre, sinon désélectionne **et** repasse en Sélection (comme V). Un polygone en cours est terminé, comme quand on change d'outil.
- **Clic droit sur une forme → Préréglages** : « Enregistrer comme nouveau préréglage » (le style de la forme, dans les préréglages de son outil) et « Remplacer un préréglage » (vignettes numérotées).
- **Place de la barre d'outils** : ⚙ de la barre de titre → « En haut » (d'origine, par défaut), « À gauche », « À droite ». En colonne, elle passe sur deux colonnes (ou trois) quand la fenêtre est trop basse ; les panneaux de préréglages et de tampons s'ouvrent à côté d'elle. Le réglage est dans l'éditeur (avec la taille des barres), pas dans la fenêtre Réglages : dis-moi si tu le veux aussi là-bas.

## 14. Police des textes (29/11/2026)

- **D14 tranchée : choix de la police parmi celles installées sur l'ordinateur** (demande du propriétaire). Liste « Police » au début des options du texte et des bulles (barre d'options et « Options de dessin »), avec une recherche. **Outfit reste la police par défaut** (« Outfit (Snappy) » en tête de liste) : les textes existants et les nouveaux textes sans choix se dessinent exactement comme avant.
- Liste lue par la crate `fontdb` (dossiers de polices de macOS et de Windows), une fois, en tâche de fond à l'ouverture de l'éditeur (139 familles sur le Mac de test, en 23 ms). Les polices cachées du système et celles sans lettres latines (braille…) sont écartées.
- Gras / italique : la vraie graisse ou le vrai italique de la famille s'il existe, sinon le faux gras et la pente de Snappy, comme pour Outfit.
- La police est enregistrée avec le texte (nom de la famille) et suit les préréglages et le dernier style utilisé. **Un projet ouvert sur un ordinateur qui n'a pas la police affiche le texte en Outfit** (l'infobulle de la liste le signale) ; les images déjà exportées ne changent pas.
- Pendant la saisie, le champ montre le texte dans la police choisie.
- **Bug corrigé au passage · le champ de saisie du texte ne s'élargissait pas** : chaque mot passait à la ligne pendant la frappe (avec Outfit aussi). Le champ suit maintenant la largeur du texte.
- Non essayé sous Windows (compilé seulement).

## 15. Décisions du 29/11/2026

Tranchées par le propriétaire : D5, D6, D7, D27, D31, D36, D42, D43 (on garde D27, D42 et D43 tels qu'ils sont). D12 et D13 notées comme réglées par les changements du 26-27/11.

- **D5 · Raccourcis macOS par défaut des nouvelles actions** : `⌃⇧5` capture défilante, `⌃⇧6` vidéo, `⌃⇧W` espace de travail (la série du bilan). Les trois raccourcis d'origine ne changent pas ; les autres actions restent sans raccourci par défaut.
- **D6 · Raccourcis Windows par défaut** (ceux de Screenpresso) : Alt+Impr. écran fenêtre, Win+Maj+Impr. écran défilement, Ctrl+Impr. écran vidéo, Ctrl+Maj+Impr. écran vidéo d'une nouvelle zone, Win+Impr. écran espace de travail. Win+Impr. écran est aussi un raccourci de Windows : s'il est refusé, les réglages l'indiquent (« Inactif : déjà pris »).
- Ces raccourcis s'appliquent aussi aux réglages existants tant que l'action n'a pas été réglée. Un raccourci effacé reste effacé. « Restaurer les raccourcis par défaut » les remet.
- **D7 · Capture macOS par ScreenCaptureKit** (`SCScreenshotManager captureImageInRect:`, macOS 15.2+). Mesuré sur un écran Retina : 16 ms contre 15,6 ms pour CoreGraphics, même définition, image identique au pixel près. Avant macOS 15.2, ou si ScreenCaptureKit échoue, CoreGraphics comme avant. D11 (masquer les icônes du bureau) reste à décider.
- **D31 · ⌘Z annule aussi les retouches d'image** (recadrage, rotation, miroir, redimensionnement…) : l'image et les annotations reviennent ensemble ; ⇧⌘Z refait. Le bouton « Annuler la dernière » de l'onglet Image reste, et ⌘Z peut le défaire.
- **D36 · `snappy --export`** écrit le format de l'extension de la sortie (`.jpg`, `.webp`, `.bmp`, `.tif`, `.gif`, `.png`), qualité JPEG des réglages ; extension inconnue : PNG comme avant.
- Non essayé sous Windows (compilé seulement) ; raccourcis Windows non essayés.

## 16. Texte : largeur avec retour à la ligne, contour en option (29/11/2026)

- **Les poignées d'un texte règlent sa largeur** (décision du propriétaire) : le texte passe à la ligne pour tenir dans le cadre, la taille de police ne change pas (elle se règle avec S / M / L, A− / A+ et « Options de dessin »). ⇧ + poignée agrandit la police comme avant. Un texte jamais étiré reste sur une ligne par ligne tapée, comme avant ; la largeur est enregistrée avec le texte (`text_width`) et suit les retouches de l'image.
- **Contour du texte en option, désactivé pour les nouveaux textes** (décision du propriétaire) : bouton « Contour » dans les options du texte sans fond. Les textes enregistrés avant ce réglage gardent leur contour (le bouton l'enlève).
- **Bug corrigé · le texte affiché pendant la saisie (et pendant un déplacement) était ~25 % plus gros que le résultat** : egui compte la taille en « em », le rendu en hauteur ascendante + descendante. Les deux donnent maintenant les mêmes lettres, donc les mêmes retours à la ligne.
- Rappel : le champ qui passait à la ligne à chaque mot pendant la frappe (capture du 29/11) est l'ancienne version installée ; corrigé au § 14, pas encore installé.

## 17. Cotes : texte et réglages par partie (02/12/2026)

Demandes du propriétaire, choix tranchés par lui (D44, D45).

- **D44 · Cote avec texte** : nouvelle vignette dans la barre de la flèche (une cote avec un T entre les pointes). La cote posée, on tape tout de suite son texte (Entrée valide, ⇧Entrée va à la ligne, Échap laisse la cote sans texte). Le texte est **centré sur le trait et orienté comme la cote**, jamais à l'envers (une cote verticale se lit de bas en haut). **Le trait s'interrompt sous le texte**, sans fond ajouté.
  - Une poignée au centre du texte le déplace. Sa place est enregistrée par rapport à la cote (`along` de 0 à 1 le long, `across` en pixels de part et d'autre), donc il suit quand on déplace la cote, qu'on en étire un bout ou qu'on retouche l'image (rotation, miroir, redimensionnement). Écarté du trait, le trait redevient entier.
  - Pour modifier le texte : double-clic sur la cote, ou « Modifier le texte… » dans « Options de dessin ».
  - Police, gras, italique, souligné, alignement, contour et lueur : options du texte affichées dans la barre quand la vignette est choisie, comme pour un texte.
  - Choisir cette vignette sur une cote sélectionnée lui ajoute un texte (saisie ouverte). Une autre vignette retire le texte (⌘Z le rend).
  - La « Cote par l'extérieur » n'a pas de vignette avec texte ; le dessin sait déjà le faire si tu la veux.
- **D45 · Réglages par partie** dans « Options de dessin » (le carré orange) d'une cote, en trois sections :
  - **Flèche** : couleur, opacité, épaisseur et type de trait (la barre d'outils règle toujours la flèche) ;
  - **Lignes de rappel** : couleur, épaisseur, type de trait (plein, pointillé, tiret-point) ;
  - **Texte** : couleur et taille, plus la police et le reste dans les options du texte.
  - Une partie non réglée **suit la flèche**, ce qui donne le dessin d'avant (rappels fins et pleins de la couleur de la flèche). « Comme la flèche » et « Par défaut » la ramènent là.
- Format : champs ajoutés `dimension_label` et `extension_style`, écrits seulement s'ils servent. Les cotes existantes se relisent et se dessinent à l'identique.
- Vérifié : tests (modèle, rendu, retouches) et un export en ligne de commande avec des cotes horizontale, verticale, en biais et par l'extérieur. **Pas essayé à la souris dans l'éditeur** : saisie à la création, poignée du texte, double-clic, sections d'« Options de dessin ». Non essayé sous Windows.
- **Vignettes d'options (après essai, 02/12/2026)** : jugées trop petites, avec des pointes de flèche trop grosses. Les vignettes d'options passent de 34 × 24 à 44 × 30 points, pour tous les outils. Les vignettes de la flèche sont dessinées trois fois plus grandes avec un trait 25 % plus fin, puis réduites. La pointe minimale de 12 pixels ne domine plus, et les pointes sont à l'échelle de la flèche. Le « T » de la cote avec texte est plus gros. Le dessin des flèches sur l'image ne change pas.

## 18. Retours d'utilisateurs (02/12/2026, soir)

Tickets transmis par le propriétaire. Choix tranchés par lui : fond transparent (D46), flèches comme l'outil Capture de Windows (D47), poignée de rotation et champ en degrés (D49), angle du texte de cote par rapport à l'image (D50).

- **Onglets des réglages illisibles** : l'onglet actif avait un texte lime sur un fond lime. Le texte de l'onglet actif est maintenant **noir**. Même chose pour l'élément choisi des listes déroulantes des réglages, qui était blanc sur lime.
- **D46 · Image collée qui dépasse** : à la fin du déplacement ou du redimensionnement d'une **image insérée** (collée, glissée, tampon image) qui sort de la capture, la capture s'agrandit juste assez pour la contenir, avec un **fond transparent**. Pour mettre deux images côte à côte.
  - Ce sont des retouches « Zone de travail » ordinaires (non destructives). Un seul ⌘Z annule à la fois le déplacement et l'agrandissement.
  - Une image insérée en partie dehors (glissée près du bord) agrandit aussi la capture.
  - Les autres annotations ne changent pas : elles sont toujours coupées au bord.
- **D47 · Flèches pendant la sélection de zone** : sans sélection, ou pendant un tracé à la souris, les flèches déplacent le **curseur d'un pixel de l'écran** (Maj : 10). Le vrai curseur suit.
  - **Espace** ou **Entrée** fixe le premier coin, puis les flèches tirent le second.
  - Ensuite, **Espace** fixe le second coin et **Entrée** le fixe et copie. Échap abandonne le tracé.
  - Une zone déjà tracée se décale toujours aux flèches, comme avant. Ça marche aussi avec la pipette.
- **D48 · Échap pendant la sélection de zone** : la touche était déjà gérée, mais Windows peut refuser le clavier à la surcouche (processus lancé en arrière-plan). Deux corrections :
  - la surcouche prend le premier plan en se rattachant un instant au fil de la fenêtre active ;
  - si elle n'a quand même pas le clavier, Échap est lue directement, avec un contrôle toutes les 50 ms.
  - Rien ne change sous macOS. **Non essayé sous Windows.**
- **Pré-réglages et épaisseur** : l'épaisseur réglée au curseur des options de dessin (et la taille du texte) n'était pas dans le style, et un pré-réglage revenait donc à S / M / L.
  - Le style garde une **épaisseur libre** et une **taille de texte libre** (`custom_stroke`, `custom_text`, en points), que les pré-réglages enregistrent.
  - Sélectionner une forme reprend sa taille : la lettre S / M / L qui correspond, sinon la valeur libre, et aucune lettre n'est alors mise en avant. **Différence avec avant** : la forme suivante est dessinée à cette taille.
  - Cliquer S / M / L (ou 1 / 2 / 3) oublie la valeur libre.
- **D49 · Rotation du texte** : une **poignée ronde** au-dessus du texte sélectionné le fait tourner autour de son centre (Maj : par pas de 15°). Un champ « Rotation » en degrés est dans « Options de dessin », avec « Droit » pour revenir à 0°.
  - Un texte tourné n'a plus de poignées pour l'étirer (il tourne, se déplace, se modifie).
  - Pendant la saisie, le texte s'affiche droit.
  - Un quart de tour ou un miroir de l'image tourne aussi le texte déjà tourné. Un texte droit reste droit, comme avant.
- **D50 · Cotes : chaque élément à part** : une cote sélectionnée a **un carré par élément**, à côté de lui : la double flèche, chaque ligne de rappel, le texte. Le nom de l'élément s'affiche au survol. Chaque carré ouvre ses propres options :
  - **Flèche** : comme avant (couleur, opacité, épaisseur, trait, vignettes) ;
  - **Ligne de rappel 1** et **Ligne de rappel 2**, **chacune à part** : couleur, épaisseur, type de trait. Régler l'une ne touche plus l'autre ;
  - **Texte** : couleur, taille, **rotation**, saisie, police.
  - Le texte de cote tourne aussi par sa poignée ronde. Son angle est **par rapport à l'image** : tourner la cote ne le change plus. « Le long de la cote » le ramène au comportement d'avant. Le trait se coupe sur l'étendue réelle du texte tourné.
  - Un **pré-réglage enregistre le tout** : épaisseurs, réglages des deux rappels, couleur et angle du texte. Une nouvelle cote les reprend.
  - Ce qui est remplacé : la fenêtre unique en trois sections (D45). Changer la couleur de plusieurs formes à la fois ne touche pas aux réglages des parties.
- Format : champs ajoutés, écrits seulement s'ils servent : `rotation` (annotation), `extension_end`, `angle` (texte de cote), et dans le style `custom_stroke`, `custom_text`, `dim_extensions`, `dim_label_color`, `dim_label_angle`. Les fichiers existants se relisent à l'identique.
- Vérifié :
  - tests (360) ;
  - un export en ligne de commande avec un texte de cote tourné, deux rappels différents et deux textes tournés.
- **Pas essayé** :
  - à la souris : poignée de rotation, carrés des cotes, image collée déplacée hors du cadre, flèches et Espace pendant la sélection de zone ;
  - sous Windows (Échap, premier plan, curseur aux flèches).
- **Saisie du texte d'une cote (après essai, 02/12/2026)** : pendant la saisie, le trait passait sous le texte tapé et le rendait difficile à lire. Le trait s'écarte maintenant **pendant la saisie**, à la largeur du texte tapé (un peu de place dès la première lettre). Le rendu est refait à chaque lettre. Un texte de cote transparent n'est pas dessiné du tout, contour compris.

## 19. Barre d'options, accolade, formes à plusieurs parties (02/12/2026, nuit)

Demandes du propriétaire après essai. Choix tranchés par lui : toutes les formes composées, avec tous les réglages possibles par partie (D51).

- **Barre d'options par-dessus l'image** : quand une sélection ou des options longues font passer la barre à la ligne, les lignes en plus **glissent par-dessus l'image** en 0,15 s, au lieu de la décaler.
  - Une seule ligne est réservée : la plus haute ligne seule vue jusque-là. L'image ne bouge donc plus au fil des outils et des sélections.
  - Un liseré sépare les lignes en plus de l'image. L'image reste cliquable sous la zone vide.
  - L'animation ne coûte rien hors du glissement (pas de rendu en continu).
- **Accolade pendant le tracé** : l'aperçu montrait un rectangle. Il montre maintenant l'accolade elle-même, avec ses courbes découpées en petits segments.
- **D51 · Formes à plusieurs parties** : comme pour les cotes (D50), une forme composée sélectionnée a **un carré par partie**, avec le nom de la partie au survol :
  - **Bulle** : cadre, pointe, texte ;
  - **Pastille numérotée** : disque, pointe (ou lien, ou épingle), numéro ;
  - **Loupe** : lentille, repère sur la zone grossie, liaison ;
  - **Rectangle, ellipse, polygone** : contour, remplissage ;
  - **Texte sur fond** : fond, texte ;
  - **Tampon texte** : cadre, texte, fond.
- Réglages de chaque partie :
  - toutes : **couleur** (avec un bouton pour revenir au défaut : « Comme la forme », « Automatique » ou « Par défaut ») et **opacité** ;
  - pointe d'une bulle : **largeur** ;
  - pointe d'une pastille : **forme** (pointe, lien, flèche, épingle), puis **largeur** ou **épaisseur et type de trait** ;
  - numéro : **taille** ;
  - textes : **taille**, plus police, gras et alignement ;
  - remplissage : **niveau** (intérieur ou extérieur) ;
  - repère et liaison d'une loupe : **épaisseur et type de trait**.
- Le carré de la forme garde ses options habituelles, plus ce que la forme n'avait pas :
  - **arrondi** du cadre d'une bulle, du fond d'un texte, d'un tampon texte ;
  - **épaisseur et trait** du cadre d'un tampon texte ;
  - **trait** de la lentille.
- Les tailles des parties suivent les retouches de l'image (redimensionnement).
- Les **pré-réglages enregistrent les parties**, outil par outil. Une nouvelle forme reprend les parties de la dernière forme de son outil sélectionnée, comme pour la couleur.
- Format : champ `pieces` de l'annotation (parties `body`, `pointer`, `text`, `fill`, `source`, `link`), écrit seulement s'il sert. Une partie revenue à ses défauts disparaît. `PartStyle` gagne `opacity`, `size` et `radius`. Les fichiers existants se relisent et se dessinent à l'identique.
- Vérifié : tests (362, dont le rendu des parties et l'aperçu de l'accolade) et un export avec les six formes réglées partie par partie.
- **Pas essayé à la souris** : carrés et fenêtres des parties, glissement de la barre d'options, aperçu de l'accolade. Non essayé sous Windows.

## 20. Retours après essai sous Windows (03/12/2026)

- **Flèches pendant la sélection de zone** : sous Windows, chaque flèche partait en diagonale ou de deux pixels. Le curseur système déplacé revient comme un mouvement de souris, décalé d'un pixel, qui remplaçait le curseur clavier. Un mouvement à moins de 2 points du curseur clavier est maintenant pris pour cet écho et ignoré ; un vrai mouvement de souris reprend la main comme avant.
- **Volet d'options qui glisse vide** : la zone flottante d'egui garde la taille de l'image précédente, donc le contenu restait coupé à une ligne pendant que le liseré descendait (sur Mac aussi, quelle que soit la place de la barre d'outils). Le contenu est maintenant posé dans une sous-zone découpée à la hauteur montrée, sans zone de défilement.
- **Fenêtre « Options de dessin » déplaçable** : on la glisse par un endroit libre (curseur main). Elle garde ce décalage par rapport à son carré tant qu'elle reste ouverte sur la même partie ; une autre forme ou partie la remet à côté du carré.
- **Grandes barres sous Windows** : ×1,1 au lieu de ×1,3 (décision de l'utilisateur). Mac et « Compactes » inchangés.
- **Survol dans la fenêtre principale** : loupe, roue, agrandir, fermer, dossier et « Nouveau… » prennent le fond des boutons au survol ; les petites flèches de menu aussi.
- Vérifié : tests (362), clippy. **Pas essayé à la souris** ni sous Windows.

## 21. Bulles et pastilles : taille, contour, lien (03/12/2026)

- **Taille selon le texte, ou à la main** (champ `box_size`, absent tant qu'on ne l'a pas réglée) :
  - bulle : le cadre suit le texte, comme avant. Une poignée de taille (coin bas droit du cadre) ou les champs largeur × hauteur l'agrandissent autour du texte, jamais plus petit que lui. « Auto » revient à la taille du texte ;
  - pastille : **changement demandé** : sans taille choisie, le disque grandit pour tenir son numéro (long numéro, lettres, chiffres romains, ou numéro agrandi dans ses options) au lieu de réduire le numéro. Un chiffre ou deux : même disque qu'avant. Une poignée (bas gauche du disque) ou le champ « diamètre » fixent la taille ; le numéro se réduit alors pour tenir, sauf taille de numéro choisie.
- **Contour à part du remplissage** : nouvelle partie « Contour » (carré en haut de la bulle, en haut à gauche de la pastille) avec couleur, opacité, épaisseur (0 : aucun) et type de trait.
  - Bulle : aucun contour par défaut. Le contour entoure le cadre et sa pointe d'un seul trait, tout à l'extérieur.
  - Pastille : c'est le liseré contrasté d'avant, désormais réglable ou retirable.
  - Le carré de la forme gagne « Remplissage » (opacité du fond seul, 0 % : vide). Sans réglage, la pointe d'une bulle suit le fond et ne se voit pas à travers un fond translucide.
- **Lien d'une bulle** : la pointe peut devenir un lien terminé par un point ou une flèche, comme pour les pastilles (champ `bubble_tail`). Il part du bord du cadre, avec sa couleur, son épaisseur et son trait. Le style retient ce choix pour les bulles suivantes.
- Les tailles choisies suivent le redimensionnement de l'image. Les fichiers existants se relisent et se dessinent à l'identique, sauf les pastilles à long numéro (disque agrandi au lieu du numéro réduit).
- Vérifié : tests (365, dont le rendu du contour, du fond vide, de la flèche et des tailles) et un export de huit bulles et pastilles. **Pas essayé à la souris** : poignées de taille, fenêtres d'options. Non essayé sous Windows.

## 22. Dossier des captures, fermeture de l'espace de travail, barre d'outils (03/12/2026)

- **Dossier des captures** : nouveau réglage « Dossier des captures » (onglet Capture, section Enregistrement, champ `captures_dir`).
  - Le réglage qui existait, « Dossier des images enregistrées », ne concerne que les copies annotées du bouton « Enregistrer ». Les captures d'origine allaient toujours dans `captures/` du dossier des données, d'où la surprise sous Windows (`AppData\Roaming\Snappy\data\captures`).
  - Vide (défaut) : rien ne change. Choisi : les nouvelles captures y vont et l'espace de travail (« Base ») affiche ce dossier, même ouvert, sans relance. Les captures déjà prises restent dans l'ancien dossier.
  - Le nom des captures suit toujours le réglage « Nom du fichier », y compris dans un dossier choisi et dans les sous-espaces (collage, fusion : ils prenaient le nom par date).
  - Les annotations (`.json`) et les vignettes (`.thumbnails`) se rangent à côté des images, et chaque sous-dossier devient un espace de travail.
  - Un bouton « Captures » rejoint « Dossier des données » et « Images enregistrées » (onglet Général).
- **Espace de travail qui se fermait seul** : la fermeture automatique (3 s après la perte du focus) se déclenchait quand « Ouvrir le dossier » donnait le focus à l'Explorateur ou au Finder. Après une action qui ouvre une autre application (dossier, Afficher dans le dossier, ouvrir avec l'application par défaut, partage, courriel, impression, documents, réglages), la fenêtre attend qu'on y revienne avant de recompter.
- **Barre d'outils en colonne sous le volet d'options** : quand le volet d'options déborde sur plusieurs lignes, les outils à gauche ou à droite descendent avec lui au lieu d'être recouverts. Le nombre de colonnes ne bouge pas pendant le glissement.
- **Vignettes de style illisibles** : avec une largeur de trait choisie à la main, la forme remplissait la vignette (Mac compris). **Décision de l'utilisateur : les vignettes restent en M, pas plus.** Trait, texte et tampon y sont bornés à la taille M (S reste plus fin) ; le dessin garde la taille choisie. Sur un écran 1× (Windows à 100 %), les vignettes sont aussi dessinées à 2× puis réduites, pour garder les proportions du Mac.
- Les icônes elles-mêmes sont déjà intégrées à l'exécutable (police Lucide) et restent nettes à 1× : des images SVG n'auraient rien changé aux vignettes.
- Vérifié : tests (369), clippy. **Pas essayé à la souris** ni sous Windows.

## 23. Zone ajustée, outil Cote, texte sur les flèches, presse-papiers, flèches du clavier (07/12/2026)

- **Zone toujours ajustée** (demande de l'utilisateur : « ça doit tout le temps fit ») : toute annotation qui dépasse de l'image l'agrandit (fond transparent), et la zone rétrécit quand on la supprime ou la ramène. Sert à poser un titre (rectangle + texte) au-dessus de la capture.
  - Toutes les formes comptent, sauf les effets (flou, pixellisation, surligneur, projecteur, loupe). Une forme dont seul le trait déborde (dessinée contre le bord) ne compte pas.
  - Nouvelle retouche `Fit { left, top, right, bottom }` (dernière de la liste `edits`), recalculée après chaque modification, jamais pendant un glissement, une saisie ou un polygone. Remplace l'agrandissement d'avant, qui ne visait que les images collées et ne rétrécissait jamais.
  - Seulement après une modification : une capture ouverte reste telle qu'enregistrée. Les anciens agrandissements (retouches « Zone de travail ») restent tels quels. ⌘Z annule ensemble la modification et l'ajustement.
- **Outil « Cote »** (touche D, icône dessinée) : cote, cote avec texte, cote par l'extérieur, cote par l'extérieur avec texte. L'outil Flèche garde flèche simple, double, grosse et connecteur.
  - Style : champ `dimension` pour l'outil Cote ; `arrow` pour l'outil Flèche (une cote retenue d'avant y devient une flèche simple).
  - Les cotes existantes s'ouvrent avec l'outil Cote (options, préréglages).
- **Texte sur les flèches** : la cote par l'extérieur accepte un texte, et l'outil Flèche a un bouton « Texte » (police, contour… comme les cotes).
  - Texte sur le trait d'une flèche droite : le trait s'interrompt dessous ; à côté, courbée ou grosse flèche : la flèche telle quelle.
  - Poignées : déplacer le texte, le tourner ; carré d'options du texte ; double-clic pour le modifier. Même champ `dimension_label`.
- **« Enregistrer » copie aussi l'image** après la sélection de zone (réglage du presse-papiers « Comme Snappy » ; les autres réglages restent maîtres).
  - Bouton « Copier » : renommé « Copier et supprimer » (décision de l'utilisateur), même comportement. La barre est comptée plus large (540 points) pour rester dans l'écran.
- **Poignée de rotation** (textes, texte des flèches et des cotes) : bleue, plus grande, avec une flèche circulaire. Les autres poignées restent vertes.
- **⌘C / Ctrl+C sur une forme sélectionnée** : la forme est copiée, à coller par ⌘V / Ctrl+V dans Snappy, et mise en image dans le presse-papiers pour les autres applications. Sans sélection, ⌘C copie l'image entière comme avant. Sous Windows, Ctrl+V sans rien dans le presse-papiers ne donnait aucun évènement : l'image de la forme y remédie.
- **Flèches du clavier** : la sélection bouge d'un pixel (⇧ : dix). Une suite d'appuis s'annule d'un seul ⌘Z.
- Vérifié : tests (372), clippy, un export (flèches avec texte, cote par l'extérieur avec texte, zone agrandie par `Fit`). **Pas essayé à la souris** ni sous Windows.

## 24. Redimensionner un texte agrandit le texte (07/12/2026)

- **Changement demandé par l'utilisateur** : tirer le cadre d'un texte agrandit ou rétrécit le texte (taille de police, proportions gardées). Avant (§16), le cadre réglait la largeur avec retour à la ligne.
- ⇧ + glisser garde l'ancien comportement : seule la largeur change, le texte passe à la ligne et garde sa taille.
- Un texte à largeur réglée garde ses retours à la ligne : la largeur suit la taille.
- Vérifié : tests (373). **Pas essayé à la souris.**
