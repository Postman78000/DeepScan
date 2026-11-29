# DeepScan — Cahier des charges

Nov 29, 2026 · @Frédéric OBELLIANNE

## 1. Objet et périmètre

DeepScan remplace les scripts ScanSurface par une application unique qui lit, valide, affiche et exporte des C-scans de plusieurs scanners. La version 1 couvre les deux modèles à ultrasons déjà traités par ScanSurface ; l'architecture accueille ensuite le radar (GPR) et le Ferroscan sans réécriture.

| Lot | Périmètre |
| --- | --- |
| V1 (obligatoire) | Ultrasons : Mantis (profondeur, mm), OmniScan épaisseur (mm), OmniScan amplitude (%) ; vue 2D, vue 3D, rapport PDF, exports PNG/TIFF/JPEG, CSV, STL, OBJ, STEP |
| V2 (prévu) | A-scan ponctuel (fichier type BZ253MANTIS.txt), B-scan extrait d'un C-scan, DXF et PLY |
| V3 (hors V1) | Radar béton (SEG-Y, exports texte, pile de tranches), Ferroscan (Imagescan / Quickscan) |

**Décisions déjà prises (29/11/2026)** : la grandeur Mantis est une profondeur en mm ; les amplitudes négatives sont conservées ; l'orientation de l'axe Index suit le script unifié CScanToImage (0 en bas, première ligne du fichier = Index le plus haut).

### Vocabulaire imposé (code et interface)

| Terme | Définition | Nom dans le code |
| --- | --- | --- |
| A-scan | Signal brut en un point : amplitude en fonction du temps ou de la profondeur | `AScan` |
| B-scan | Coupe verticale le long d'une ligne de balayage (position × profondeur) | `BScan` |
| C-scan | Vue de dessus X × Y ; chaque cellule porte une valeur (amplitude, profondeur, épaisseur, temps de vol) | `CScan` |
| Tranche de profondeur | C-scan radar à une profondeur donnée ; une pile de tranches forme un volume | `DepthSlice`, `SliceStack` |
| Axe Scan | Axe X, sens d'avance de la sonde (colonnes du fichier) | `scan` |
| Axe Index | Axe Y, décalage entre passes (lignes du fichier) | `index` |
| Sans mesure | Cellule sans valeur exploitable (NaN, ---, ND…) | `NaN` en mémoire |
| Profil | Description déclarative d'un couple modèle × grandeur | `ScannerProfile` |

## 2. Existant ScanSurface

ScanSurface est un ensemble de six scripts autonomes (avril-mai 2025), compilés en .exe, qui dupliquent la lecture, la palette et le rendu. DeepScan en reprend les fonctions utiles et corrige les défauts listés en 2.3.

### 2.1 Scripts

| Script | Date | Rôle | À reprendre |
| --- | --- | --- | --- |
| CScanToImage | 26/05/2025 | Script unifié Mantis + Omni : détection du format, image, PDF avec échelles et métadonnées | Référence fonctionnelle (orientation, mise en page PDF) |
| CScanOmniToImage | 27/04/2025 | Omni seul, image ; masque les valeurs négatives | Non (masquage rejeté) |
| CScanMantisToImage | 26/04/2025 | Mantis seul, image | Non |
| C-ScanVersImage | 25/04/2025 | Omni, image + PDF vectoriel, export 3D STL et OBJ+MTL coloré, export CSV, palettes .pal | Exports 3D, options DivX/DivY/DivZ |
| MantisVersImage | 25/04/2025 | A-scan (profondeur / amplitude) en deux bandes d'image | Lecture A-scan (V2) |
| Archives (scripts) | 04-05/2025 | Versions intermédiaires | Non (orientation Mantis obsolète) |

### 2.2 Fichiers d'exemple

| Fichier | Modèle / grandeur | Grille (lignes × colonnes) | Pas Scan / Index (mm) | Sans mesure | Encodage, fin de ligne |
| --- | --- | --- | --- | --- | --- |
| cscan/Mantis.txt (= bz253\_csv\_omni.txt) | Mantis, profondeur mm | 188 × 244 | 1,0033 / 0,7957 | `NaN` | cp1252, LF, tabulation finale |
| cscan/omni\_thickness.txt (= fichier\_thickness.txt) | OmniScan, épaisseur mm | 501 × 501 | 1 / 1 | `---`, `ND` | ASCII, CRLF |
| cscan/omni\_amplitude.txt (= fichier\_amplitude.txt) | OmniScan, amplitude % | 248 × 281 | 1 / 0,8 | `---` | ASCII, CRLF |
| BZ253MANTIS.txt | A-scan : 1 210 couples profondeur (-0,565 à 16 mm) / amplitude % | 2 lignes | — | — | ASCII |

Palettes : XML `<palette><allColors><color red green blue/>` (aerospatiale256, rainbow256) et .pal texte `R,G,B,A` (pspalette\_bleu\_violet = fred.pal), 256 couleurs chacune.

### 2.3 Défauts à corriger

1. **Détection par défaut erronée** : un format inconnu est traité comme Mantis. DeepScan refuse un format non reconnu.
2. **Détection par le nom** impossible : bz253\_csv\_omni.txt est un fichier Mantis. La détection lit l'en-tête.
3. **Légende d'amplitude fausse** : graduations de -200 à 200 % alors que les couleurs sont étalées entre min et max mesurés. Couleurs et légende utilisent une seule plage.
4. **Palette imposée** : l'amplitude force les niveaux de gris. Elle devient un défaut de profil, modifiable.
5. **Origine ignorée** : les échelles partent de 0 même si IndexStart vaut -44,8 ou 26,5 mm. DeepScan utilise ScanStart / IndexStart, ou les étiquettes d'axe Omni.
6. **Recadrage destructif** : certaines versions suppriment lignes et colonnes vides, ce qui décale les coordonnées. La grille complète est conservée ; le recadrage est un choix d'affichage.
7. **Exports 3D fragiles** : NaN ou -1 injectés comme hauteur, noms de fichiers en dur (surface.obj, output.stl), couleur divisée par Z.max.
8. **Rendu lent** : un rectangle dessiné par cellule. DeepScan calcule l'image en Rust, directement dans un tampon de pixels.
9. **Image à 1 px/mm tronquée** : `int(largeur_mm)` déforme les cellules non entières (pas de 0,7957 mm). Résolution configurable, proportions exactes.
10. **Encodage** : détection statistique sur tout le fichier, lente ; « µs » mal décodé dans l'en-tête Mantis.

## 3. Profils de scanners

Un profil est un fichier déclaratif (YAML) par couple modèle × grandeur ; ajouter un scanner ne demande ni nouveau script ni modification du cœur. La V1 livre trois profils ultrasons ; les profils radar et Ferroscan sont spécifiés mais non livrés.

### 3.1 Champs obligatoires d'un profil

| Champ | Contenu | Exemple |
| --- | --- | --- |
| `id`, `label` | Identifiant et nom affiché | `omniscan_thickness`, « OmniScan — épaisseur » |
| `family` | `ultrasound`, `gpr`, `ferroscan` | `ultrasound` |
| `quantity`, `unit` | Grandeur et unité (mm, %, ns, dB) | `thickness`, `mm` |
| `detect` | Règles d'identification sur l'en-tête (clés présentes, valeur de `Type`) | `Scan Qty.(sample)` + `Type = C-Scan Thickness` |
| `header_keys` | Clés attendues, obligatoires ou facultatives, avec type | `Scan Resol. (mm)`: float, obligatoire |
| `grid` | Source des quantités, pas et origine Scan/Index | clés d'en-tête ou étiquettes d'axe |
| `axes` | Sens des axes et position de la première ligne | première ligne = Index max |
| `layout` | Ligne d'étiquettes Scan, colonne d'étiquettes Index, séparateur final | `labels: both` |
| `no_data` | Jetons « sans mesure » | `['---', 'ND']` |
| `valid_range` | Plage physique dure (rejet) | 0 ≤ v ≤ 200 mm |
| `expected_range` | Plage attendue (avertissement), lue dans l'en-tête si possible | Min/Max Thickness |
| `parameters` | Paramètres métier exposés et valeurs par défaut (voir 5.1) | épaisseur nominale |
| `display` | Palette, plage de couleurs, sens de l'axe Z en 3D, seuils | palette `rainbow256` |

### 3.2 Profils V1

|  | Mantis — profondeur | OmniScan — épaisseur | OmniScan — amplitude |
| --- | --- | --- | --- |
| Grandeur, unité | Profondeur, mm | Épaisseur, mm | Amplitude, % |
| Identification | clé `ScanQty (sample)` | clé `Scan Qty.(sample)` + `Type` contient « Thickness » | clé `Scan Qty.(sample)` + `Type` contient « Amplitude » |
| Quantités | `ScanQty (sample)`, `Index Qty. (sample)` | `Scan Qty.(sample)`, `Index Qty. (sample)` | idem |
| Pas | `Scan Resol. (mm)`, `Index Resol. (mm)` | idem | idem |
| Origine | `ScanStart (mm)`, `IndexStart (mm)` | étiquettes d'axe ; `IndexStart` en métadonnée | idem |
| Disposition | Matrice nue après une ligne vide ; tabulation finale | Ligne `mm` + étiquettes Scan ; 1re colonne = étiquette Index décroissante | idem |
| Première ligne | Index le plus haut (décision 29/11) | Index le plus haut (étiquettes) | idem |
| Sans mesure | `NaN` | `---`, `ND` | `---` |
| Plage dure | 0 à `Wall Thick. (mm)` + 10 % | 0 à 200 mm | `Ampl. Start (%)` à `Ampl. End (%)` |
| Plage attendue | 0 à `Wall Thick. (mm)` | `Min Thickness` à `Max Thickness` | — |
| Valeurs négatives | Rejet | Rejet | Conservées |
| Cas spécifiques | `Amplitude Unit = Percentage` ignoré (incohérent) | 9,3 % des points sous `Min Thickness` dans l'exemple : avertissement, pas rejet | 15 % des points à 200 % : comptés comme saturés ; les zéros sont des mesures |
| Palette par défaut | rainbow256 | rainbow256 | niveaux de gris |

### 3.3 Profils futurs (V3, spécifiés seulement)

| Famille | Modèles | Grandeur | Paramètres spécifiques | Contrôles |
| --- | --- | --- | --- | --- |
| Radar béton (GPR) | Hilti PS 1000 X-Scan, Screening Eagle GP8000/8100/8800, IDS/Leica C-thrue | Amplitude par tranche, profondeur | Permittivité relative ou vitesse (profondeur = v × t / 2, v = c / √εr) | Pas temporel constant, profondeur ≤ portée du modèle |
| Ferroscan | Hilti PS 200 / 250 / 300 | Enrobage, mm ; diamètre estimé | Diamètre de barre supposé, enrobage minimal | Enrobage ≤ \~200 mm ; Imagescan (grille) ou Quickscan (ligne) |

Les formats réels radar et Ferroscan restent à obtenir : aucun fichier d'exemple n'existe dans ScanSurface.

## 4. Lecture et validation des fichiers

Chaque fichier passe par cinq étapes, et chaque anomalie produit un message classé Erreur (fichier refusé), Avertissement (fichier accepté, anomalie signalée) ou Info. Le rapport de validation est affiché, exporté en JSON et repris dans le PDF.

1. **Décodage** : détection BOM (UTF-8, UTF-16 LE/BE), puis essai UTF-8 strict, repli cp1252 ; fins de ligne LF, CRLF, CR.
2. **En-tête** : lignes `clé = valeur` (espaces tolérés, une ligne vide ou un bloc multiligne avant la matrice) ; conversion numérique avec virgule ou point décimal et signe `+`.
3. **Identification du profil** : le premier profil dont toutes les règles `detect` sont satisfaites ; aucun ou plusieurs → Erreur avec la liste des profils candidats. Le profil peut aussi être forcé par l'utilisateur.
4. **Matrice** : séparateur détecté parmi tabulation, `;`, `,` (la virgule n'est séparateur que si elle n'est pas décimale) ; champ vide final ignoré ; jetons du profil convertis en NaN.
5. **Cohérence physique** : contrôles ci-dessous.

| Code | Contrôle | Niveau |
| --- | --- | --- |
| V01 | Clés obligatoires du profil présentes et typées | Erreur |
| V02 | Nombre de lignes = `Index Qty`, nombre de colonnes = `Scan Qty` | Erreur |
| V03 | Toutes les lignes ont le même nombre de champs | Erreur |
| V04 | Pas Scan et Index > 0 | Erreur |
| V05 | Étiquettes d'axe (Omni) régulières : écart constant à 0,5 % près et égal au pas de l'en-tête | Erreur si irrégulier, avertissement si écart avec l'en-tête |
| V06 | Jeton non numérique inconnu du profil | Avertissement (compté, traité en NaN) |
| V07 | Valeur hors plage dure (`valid_range`) | Erreur au-delà de 1 % des cellules, sinon avertissement et cellule masquée |
| V08 | Valeur hors plage attendue (`expected_range`) | Avertissement avec nombre et pourcentage |
| V09 | Valeurs saturées (égales à une borne d'amplitude) | Info avec pourcentage |
| V10 | Proportion de cellules sans mesure | Info ; avertissement au-delà de 50 % |
| V11 | Aucune valeur valide | Erreur |
| V12 | Lignes ou colonnes entièrement vides | Info (conservées) |
| V13 | Unité déclarée incohérente avec le profil (cas Mantis) | Info |

Les seuils 0,5 %, 1 % et 50 % sont des valeurs par défaut réglables par profil. Les fichiers d'exemple de ScanSurface constituent le jeu de référence : ils doivent être acceptés, avec les avertissements attendus (V08 pour omni\_thickness, V09 pour omni\_amplitude, V13 pour Mantis).

## 5. Paramètres métier et visualisation

L'utilisateur règle les paramètres du profil actif dans un panneau latéral ; chaque modification met à jour la vue 2D, la vue 3D et les statistiques sans relire le fichier. Les réglages se sauvegardent en « préréglage » JSON réutilisable.

### 5.1 Paramètres par famille

| Famille | Paramètre | Unité | Défaut |
| --- | --- | --- | --- |
| Toutes | Palette (XML ou .pal, 256 couleurs ; palettes fournies + import) | — | selon profil |
| Toutes | Plage de couleurs : auto (min/max mesurés), en-tête, ou manuelle | unité du profil | auto |
| Toutes | Seuils d'alerte (1 à 3), chacun avec sens « sous » ou « au-dessus » et couleur | unité du profil | aucun |
| Toutes | Couleur des cellules sans mesure (ou transparent) | — | transparent |
| Ultrasons | Épaisseur nominale | mm | `Wall Thick. (mm)` si présent |
| Ultrasons | Vitesse du son (sert seulement aux grandeurs en temps de vol) | m/s | 5 920 (acier, onde longitudinale) |
| Radar (V3) | Permittivité relative εr ou vitesse de propagation | — ou m/ns | εr = 6 (béton) |
| Ferroscan (V3) | Diamètre de barre supposé ; enrobage minimal | mm | 12 ; 30 |

La perte d'épaisseur est calculée et affichable : (nominale − mesurée) / nominale, en %.

### 5.2 Vue 2D (carte C-scan)

- Carte à l'échelle réelle (cellules rectangulaires si les pas Scan et Index diffèrent), axes gradués en mm avec l'origine du fichier, légende de couleurs cohérente avec la plage utilisée.
- Zoom, déplacement, recadrage automatique optionnel sur la zone mesurée.
- Lecture au survol : position Scan/Index, valeur, unité, état (mesurée, sans mesure, saturée, sous seuil).
- Isolignes optionnelles : nombre de niveaux ou valeurs explicites, étiquetées.
- Seuils colorés : cellules au-delà d'un seuil peintes dans la couleur du seuil (ex. profondeur ou épaisseur insuffisante en rouge), par-dessus la palette.
- Outil de coupe : tracé d'une ligne Scan ou Index → profil 1D de la valeur (préfigure le B-scan V2).
- Statistiques sur toute la carte ou sur un rectangle sélectionné : nombre de cellules mesurées et sans mesure, min, max, moyenne, écart-type, médiane, % sous et au-dessus de chaque seuil, % saturé, surface concernée en mm², histogramme.

### 5.3 Vue 3D

- Surface Z = valeur mesurée, coloration par la palette et les seuils, cellules sans mesure laissées en trou (jamais Z = 0 ou -1).
- Profondeur Mantis : axe Z orienté vers le bas par défaut (les points peu profonds près de la surface supérieure), inversable.
- Exagération verticale réglable (1 à 50, défaut 1 en mm réels).
- Rotation, zoom, vues normalisées (dessus, face, côté, isométrique), capture d'image.
- Option solide : surface fermée par une base plane et des flancs (requis pour STEP et STL imprimable).
- Radar (V3) : empilement de tranches avec curseur de profondeur et transparence.

## 6. Exports et rapport

Tous les exports partent de la même grille validée et portent en métadonnées le fichier source, le profil et les paramètres appliqués. Les noms de sortie dérivent du fichier source ; rien n'est écrit en dur.

| Format | Contenu | Exigences | Lot |
| --- | --- | --- | --- |
| PNG / TIFF / JPEG | Carte C-scan seule | Résolution en px/mm réglable ; PNG et TIFF sans perte, transparence des cellules sans mesure | V1 |
| PDF | Rapport (6.1) | A4 paysage ou portrait, carte vectorielle ou image ≥ 300 dpi | V1 |
| CSV | Grille avec étiquettes d'axe en mm | Séparateur `;` et virgule décimale (Excel FR) ou `,` et point, au choix ; UTF-8 avec BOM | V1 |
| JSON | Rapport de validation et statistiques | Schéma versionné | V1 |
| OBJ (+ MTL) | Maillage triangulé coloré | Trous pour les cellules sans mesure ; couleurs = palette affichée | V1 |
| STL | Maillage triangulé | Binaire ; option solide fermé (étanche) | V1 |
| STEP (AP214) | Surface ou solide B-Rep | Écrit par le cœur Rust : surface B-spline interpolée sur la grille (degré 1 par défaut), ou solide par base plane + flancs ; jamais un maillage déguisé ; zones sans mesure exclues ou bouchées selon option | V1 |
| DXF | Contour, isolignes, zones sous seuil | Calques par seuil | V2 |
| PLY | Maillage avec couleur par sommet | — | V2 |
| COLLADA, X3D, Word | Formats de PROFIS Detection | À évaluer | V3 |

### 6.1 Contenu du rapport PDF

Le rapport s'inspire de PROFIS Detection et de la mise en page existante de CScanToImage (titre, métadonnées à gauche, échelles graduées, palette à droite, divisions DivX / DivY / DivZ).

1. **En-tête** : titre, n° de rapport, date d'édition, opérateur, client / ouvrage / repère (champs saisis), logo optionnel.
2. **Identification** : fichier source et empreinte SHA-256, profil détecté, date d'inspection, groupe, loi focale, porte.
3. **Paramètres** : paramètres métier, plage de couleurs, seuils.
4. **Carte C-scan** : à l'échelle, axes en mm avec origine réelle, légende, isolignes et seuils si activés, échelle graphique.
5. **Vue 3D** : capture isométrique (option).
6. **Statistiques** : tableau de 5.2 et histogramme.
7. **Validation** : liste des avertissements et infos (section 4).
8. **Métadonnées complètes** de l'en-tête en annexe.
9. **Observations** : texte libre et zones d'intérêt annotées sur la carte.

## 7. Architecture, exigences, tests et lots

DeepScan est une application Windows écrite en Rust et TypeScript, avec une interface affichée dans le WebView du système (Tauri 2). Le cœur Rust (lecture, validation, modèle, traitements, exports) ne dépend d'aucune interface ; l'application de bureau et la ligne de commande l'appellent toutes deux.

&#91;embedded content: architecture DeepScan · lecture, validation, modèle, sorties\]

Les profils pilotent la lecture et la validation ; une fois validée, la grille n'est plus modifiée, et l'interface, la CLI et les exports en lisent les mêmes valeurs.

### 7.1 Modules et technologies

| Module | Rôle | Technologies |
| --- | --- | --- |
| `core` : `textio`, `reader`, `palette` | Décodage, en-tête, matrice, palettes XML et .pal | Rust, encoding_rs |
| `core` : `profile` | Chargement et schéma des profils YAML | serde, serde_yaml_ng |
| `core` : `validation` | Contrôles V01-V13, rapport | serde_json |
| `core` : `model` | `CScan`, axes, unités | Rust |
| `core` : `processing` | Statistiques, couleurs et seuils, isolignes, surface | Rust |
| `core` : `export` | Images, CSV, JSON, PDF, OBJ, STL, STEP | image, png, tiff, jpeg-encoder, pdf-writer ; maillages et STEP écrits en Rust |
| `src-tauri` | Application de bureau, commandes appelées par l'interface | Rust, Tauri 2 |
| `ui` | Fenêtre, panneau de paramètres, vues 2D et 3D | TypeScript, Vite, Canvas 2D, three.js |
| `cli` | Commandes `validate`, `render`, `export`, `report`, `profiles` | Rust, clap |

### 7.2 Exigences non fonctionnelles

| Exigence | Cible |
| --- | --- |
| Plateforme | Windows 10 / 11 64 bits, installateur NSIS, WebView2 ; code facilement migrable vers Linux (WebKitGTK) et macOS (WKWebView) |
| Performance | Fichier 501 × 501 lu et validé < 1 s ; rendu 2D < 0,5 s ; export STEP 501 × 501 < 60 s |
| Volumétrie | Jusqu'à 2 000 × 2 000 cellules en 2D sans dégradation notable |
| Langue | Interface et rapport en français ; textes externalisés pour une traduction future |
| Traçabilité | Journal horodaté ; empreinte du fichier source dans chaque export |
| Robustesse | Aucun fichier, même invalide, ne fait planter l'application : message clair et code d'erreur |
| Qualité du code | Rust : rustfmt et clippy sans avertissement ; TypeScript : vérification des types à la construction ; couverture des tests ≥ 80 % sur le cœur |

### 7.3 Tests et recette

- **Jeu de référence** : les trois C-scans d'exemple, acceptés avec les avertissements prévus en section 4, et leurs statistiques attendues (ex. Mantis : 29 151 cellules mesurées, min 0,50 mm, max 8,82 mm).
- **Variantes générées** : chaque fichier réécrit en `;` + virgule décimale, en UTF-16, en CRLF, avec en-tête tronqué, dimensions fausses, jetons inconnus.
- **Non-régression visuelle** : comparaison des PNG à des images de référence validées.
- **Exports 3D** : STL étanche en mode solide, structure et fermeture des solides STEP contrôlées par les tests ; validité B-Rep vérifiée à la recette par ouverture dans un logiciel CAO, OBJ sans sommet NaN.
- **Recette utilisateur** : comparaison de l'orientation et des valeurs avec l'écran des logiciels Mantis et OmniScan sur un même relevé.

### 7.4 Livrables

1. Code source Rust et TypeScript, profils YAML et palettes fournies.
2. Installateur Windows (interface et CLI) et script PowerShell qui le construit.
3. Tests automatisés et jeu de référence.
4. Guide utilisateur (FR) et guide « ajouter un profil de scanner ».

### 7.5 Lots

1. **Lot 1 — Cœur** : lecture, profils V1, validation, modèle, CLI `validate` et `render` (PNG), tests de référence.
2. **Lot 2 — Rapport et exports 2D** : statistiques, seuils, isolignes, PDF, CSV, JSON.
3. **Lot 3 — Interface** : fenêtre Tauri (TypeScript, WebView), vue 2D interactive, panneau de paramètres, préréglages.
4. **Lot 4 — 3D** : vue 3D, OBJ, STL, STEP.
5. **Lot 5 — Extensions (V2)** : A-scan, B-scan, DXF, PLY.

### 7.6 Questions ouvertes

- Interface de bureau : Tauri 2 est retenu (choix confirmé).
- Champs d'en-tête du rapport (client, ouvrage, n° de rapport) et logo : modèle à fournir.
- Fichiers d'exemple radar et Ferroscan à obtenir avant la V3.
- Marque et modèle exacts de l'appareil « Mantis » (Eddyfi supposé) pour le libellé du profil.
