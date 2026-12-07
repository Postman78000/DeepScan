# Guide utilisateur DeepScan 2

## 1. Ouvrir un fichier

Bouton **Ouvrir** (Ctrl+O), ou déposer le fichier dans la fenêtre. Le scanner est reconnu
d'après l'en-tête du fichier, jamais d'après son nom. Un format inconnu est refusé.
La liste **Profil** de la barre d'outils force le choix quand l'en-tête ne suffit pas ; il s'applique au fichier ouvert ensuite.

| Scanner | Grandeur | Reconnaissance |
| --- | --- | --- |
| Mantis | profondeur (mm) | clé `ScanQty (sample)` |
| OmniScan | épaisseur (mm) | `Scan Qty.(sample)` et `Type` contenant « Thickness » |
| OmniScan | amplitude (%) | `Scan Qty.(sample)` et `Type` contenant « Amplitude » |

L'onglet **Validation** liste les messages :

- **Erreur** : le fichier est refusé et le fichier précédent reste affiché ;
- **Avertissement** : le fichier est accepté, mais une anomalie est à examiner ;
- **Info** : constat sans anomalie.

| Code | Signification |
| --- | --- |
| P01, P02 | aucun profil, ou plusieurs profils, correspondent à l'en-tête |
| E01 à E03 | fichier illisible, trop gros, ou non textuel |
| V01 à V05 | en-tête, dimensions, lignes, pas ou étiquettes d'axe incorrects |
| V06 | valeurs non reconnues, traitées comme « sans mesure » |
| V07 | valeurs physiquement impossibles : masquées jusqu'à 1 % des cellules, refus au-delà |
| V08 | valeurs hors de la plage attendue annoncée par l'en-tête |
| V09 | amplitudes saturées |
| V10 à V12 | cellules sans mesure, zones vides |
| V13 | unité de l'en-tête incohérente (cas Mantis) |

## 2. Vue 2D

La carte est à l'échelle réelle : l'axe **Scan** est horizontal, l'axe **Index** vertical, 0 en bas.

- Molette : zoom. Glisser : déplacement. **Ajuster** : vue entière.
- La barre d'état affiche au survol la position, la valeur et l'état de la cellule.
- Un **double-clic droit** (ou gauche) sur la carte pose un repère : un réticule affiche la mesure du
  point (**P** pour une profondeur ou une épaisseur) et ses positions Scan et Index sur les axes.
  Un autre double-clic le déplace ; **Échap**, ou un double-clic hors de la carte, l'efface.
- **Zone de statistiques** : déplacer ou redimensionner le rectangle ; les statistiques suivent.
  **Ajouter la zone au rapport** l'enregistre avec un commentaire.
- **Coupe** : choisir un sens, puis faire glisser la ligne ; le profil est dans l'onglet **Coupe**.

Les positions Mantis viennent de `ScanStart` et `IndexStart`. Les positions OmniScan viennent des
étiquettes d'axe du fichier, qui commencent à 0 ; `IndexStart` reste visible dans l'onglet
**En-tête** et dans le rapport, mais n'est pas ajouté aux coordonnées.

## 3. Paramètres

| Réglage | Effet |
| --- | --- |
| Palette | 4 palettes fournies ; **Importer** accepte un `.xml` ou un `.pal` de 256 couleurs, dont les deux formats d'ESPalette (OmniScan V1 texte et V2 XML) |
| Plage | **Automatique** (min et max mesurés), **En-tête**, ou **Manuelle**. La carte et la légende utilisent la même plage |
| Sans mesure | transparent par défaut |
| Seuils d'alerte | jusqu'à 3, « sous » ou « au-dessus ». Si plusieurs s'appliquent, le plus sévère donne la couleur |
| Épaisseur nominale | permet, pour une épaisseur, d'afficher la **perte** : (nominale − mesurée) / nominale |
| Vitesse du son | notée dans le rapport ; aucun profil actuel ne s'en sert dans un calcul |
| Isolignes | un nombre de niveaux, ou des niveaux explicites (`2 ; 2,5 ; 4`) |
| Recadrer | cadre l'affichage sur la zone mesurée sans modifier les coordonnées ni les couleurs |

En affichage de la perte, les couleurs sont en %, en plage automatique ; les seuils et les
statistiques restent calculés sur l'épaisseur mesurée. Les isolignes suivent la grandeur affichée.

Les boutons de préréglage enregistrent ou rechargent tous les réglages ; **Valeurs du profil** revient aux défauts. Un préréglage ne se charge que
sur un C-scan de même unité.

## 4. Vue 3D

La hauteur représente la valeur mesurée. Les zones sans mesure sont des trous. Pour la profondeur
et l'épaisseur, les valeurs sont orientées vers le bas : la face par laquelle la pièce a été
contrôlée est **au-dessus**. Avec **Solide**, cette face est plane et le relief mesuré (fond,
défauts) est en dessous : le bouton **Dessous** le montre. La case **Valeurs vers le bas** inverse
ce sens.
L'**exagération verticale** (1 à 50) ne concerne que l'affichage et la capture du rapport. Une
plaque de grande taille paraît presque plate à l'échelle 1 : augmenter l'exagération pour voir le relief.

### Naviguer

| Geste | Effet |
| --- | --- |
| Glisser avec le bouton gauche | tourner |
| Glisser avec la molette enfoncée ou le bouton droit | déplacer (avec **Maj** : tourner) |
| Molette | zoomer vers le pointeur |
| Double-clic sur la pièce | afficher Scan, Index et la valeur du point mesuré le plus proche (à l'aplomb, sur la face plane) ; le point touché devient le centre de rotation |

Le **cube de navigation**, en haut à droite, suit la caméra et indique les axes Scan, Index et Z.
Cliquer une face, une arête ou un coin oriente la vue. Les boutons **Dessus**, **Dessous**, **Face**, **Côté**
et **Isométrique** font de même ; **Ajuster** recadre sans changer d'orientation. L'axe Z reste vertical.

### Affichage

| Réglage | Effet |
| --- | --- |
| Ombré | une lumière liée à l'écran fait ressortir le relief ; les couleurs sont assombries sur les pentes |
| Ombré avec contours | ajoute le bord de la zone mesurée et des trous, et la base d'un solide |
| Couleurs exactes | aucun ombrage : les couleurs sont celles de la carte et de la légende |
| Filaire | arêtes des triangles ; sur une grande grille, zoomer pour les distinguer |
| Sans perspective, Perspective | type de projection ; sans perspective, les parallèles le restent |
| Grille | quadrillage sous la pièce, calé sur Scan = 0 et Index = 0 ; son pas change avec le zoom (puissances de 10 mm) |

Pour comparer une couleur à la légende, utiliser **Couleurs exactes**.

### Plan de coupe

Choisir **Coupe selon Scan**, **selon Index** ou **selon la valeur**, puis déplacer le curseur.
La position s'affiche à côté. Le côté des grandes coordonnées est masqué (selon la valeur : ce qui
dépasse en hauteur) ; **Inverser le côté** échange les deux. Avec **Solide**, la section est fermée
par des hachures grises, qui ne sont pas des mesures. La coupe ne change ni les statistiques ni
les exports. Elle est visible dans l'image de **Capturer l'image**, mais pas dans le rapport PDF.

## 5. Exports

Bouton **Exporter**. Les noms proposés dérivent du fichier source, qui ne peut pas être écrasé.
Chaque export contient la source, son empreinte SHA-256, le profil et les réglages. Pour le STL,
ces informations sont dans un fichier joint `.stl.meta.json`.

| Format | Remarques |
| --- | --- |
| PNG, TIFF, JPEG | résolution en pixels par mm ; JPEG sur fond blanc |
| CSV | « ; » et virgule décimale (Excel français), ou « , » et point ; lignes de provenance préfixées par `#` |
| JSON | validation et statistiques |
| OBJ + MTL | mêmes couleurs que la carte |
| STL | binaire ; cocher **Solide fermé** pour un volume imprimable |
| STEP AP214 | surface ou solide B-Rep ; Z en mm réels |

Pour le STL et le STEP :

- **Solide fermé** ajoute une face plane et des flancs. La face plane est à Z = 0 : sous la
  surface, ou au-dessus quand les valeurs sont vers le bas. Si des valeurs atteignent ou traversent
  Z = 0, elle est placée 1 mm au-delà de la surface. Chaque zone mesurée isolée donne un solide distinct.
- **Boucher les zones sans mesure** interpole les valeurs manquantes. **Ces valeurs sont inventées**
  par le calcul : ne pas les utiliser comme des mesures.
- Sans bouchage, un contact en un seul point entre deux zones est retiré pour garder un volume valide.
- **Degré 1** (recommandé) passe exactement par les mesures. **Degré 3** donne une surface lisse qui
  **dépasse fortement les mesures** aux marches abruptes : sur les fichiers d'exemple, jusqu'à
  −155 % pour une amplitude minimale de −109 %, et une profondeur Mantis qui sort de la matière.
  Ne pas mesurer sur une surface de degré 3.
- L'amplitude est en % : sa hauteur 3D n'a pas de signification dimensionnelle.

## 6. Rapport PDF

Bouton **Rapport PDF** (Ctrl+R) : en-tête, identification, paramètres, carte, vue 3D,
statistiques, histogramme, validation, observations, zones d'intérêt et en-tête complet.
**DivX** et **DivY** placent une graduation tous les N échantillons, **DivZ** toutes les N couleurs.
Les zones d'intérêt et les observations sont effacées à l'ouverture d'un autre fichier.

## 7. Ligne de commande

```text
deepscan-cli validate FICHIERS… [--json DOSSIER]
deepscan-cli render   FICHIERS… [--format png|tiff|jpg] [--ppm 4]
deepscan-cli export   FICHIERS… --format png,csv,json,obj,stl,step [--solid] [--fill-holes] [--step-degree 1]
deepscan-cli report   FICHIERS… [--number …] [--operator …] [--region scan_min,scan_max,index_min,index_max:texte]
deepscan-cli profiles
```

`deepscan-cli.exe` est installé à côté de l'application, par défaut dans
`%LOCALAPPDATA%\DeepScan\`. `deepscan-cli export -h` liste toutes les options. Exemple de seuil : `--threshold below:2.5:#ff0000`.

Codes de sortie : `0` succès, `1` au moins un fichier refusé, `2` erreur d'usage ou d'export.

## 8. En cas de problème

Le journal horodaté est dans `%LOCALAPPDATA%\DeepScan\logs\deepscan.log` (Linux :
`~/.local/share/DeepScan/logs/` ; macOS : `~/Library/Application Support/DeepScan/logs/`).
