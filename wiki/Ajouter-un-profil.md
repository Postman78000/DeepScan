# Ajouter un profil de scanner

Un profil est un fichier YAML par couple **modèle × grandeur**. Aucun code n'est à modifier tant que
le fichier est un export texte : en-tête `clé = valeur`, puis une grille.

## Où le placer

- `%LOCALAPPDATA%\DeepScan\profiles\` : chargé automatiquement ;
- un dossier désigné par la variable d'environnement `DEEPSCAN_PROFILES` ;
- en ligne de commande : `--profiles-dir DOSSIER` ;
- pour le livrer avec DeepScan : `crates/core/assets/profiles/`, puis l'ajouter à la liste
  `BUILTIN` de `crates/core/src/profile.rs` et reconstruire.

Un profil utilisateur de même `id` remplace le profil livré. Un fichier invalide du dossier
utilisateur est ignoré et signalé dans le journal. Avec `--profiles-dir`, il provoque une erreur.

## Méthode

1. Copier le profil livré le plus proche.
2. Changer `id`, `label`, `quantity`, `unit`.
3. Régler `detect` pour qu'un seul profil corresponde au fichier.
4. Reporter les noms de clés de l'en-tête (la casse et les espaces multiples sont ignorés).
5. Valider : `deepscan-cli validate exemple.txt`.
6. Contrôler **l'orientation et quelques valeurs** sur l'écran du logiciel du constructeur.

## Champs

| Champ | Contenu |
| --- | --- |
| `id` | minuscules, chiffres, `_` |
| `family` | `ultrasound`, `gpr` ou `ferroscan` |
| `quantity`, `unit` | grandeur et unité. Pour un nouveau nom, ajouter `quantity.<nom>` dans `crates/core/assets/messages_fr.yaml`. La perte d'épaisseur n'existe que pour `thickness` |
| `detect.required_keys` | clés qui doivent toutes être présentes |
| `detect.type_contains` | texte que la clé `Type` doit contenir (facultatif) |
| `header_keys` | `name`, `type` (`str`, `int`, `float`), `required` |
| `grid` | clés des quantités et des pas ; `origin: header` (avec `scan_origin`, `index_origin`) ou `origin: labels` |
| `axes.first_row` | `index_max` ou `index_min` : Index de la première ligne du fichier |
| `layout.labels` | `none` : matrice nue ; `both` : ligne d'étiquettes Scan et colonne d'étiquettes Index |
| `no_data` | jetons « sans mesure », par exemple `["---", "ND", ""]` |
| `valid_range` | plage physique : V07 |
| `expected_range` | plage attendue : V08 |
| `header_range` | plage de couleurs du mode « En-tête » |
| `saturation` | `true` : les valeurs égales à une borne de `valid_range` sont saturées (V09) |
| `unit_check` | `key` et `incompatible_values` : V13 |
| `tolerances` | `label_step` (0.005), `out_of_range_error` (0.01), `no_data_warning` (0.5) |
| `parameters` | `nominal_thickness`, `sound_velocity` |
| `display` | `palette`, `color_range`, `z_inverted`, `thresholds` |

## Bornes

Une borne est une constante, ou une valeur lue dans l'en-tête :

```yaml
valid_range:
  min: 0
  max: {key: "Wall Thick. (mm)", factor: 1.1, default: 200}
```

Elle vaut `valeur × factor`, ou `default` si la clé est absente. Sans `default`, il n'y a alors pas
de borne.

## Limites actuelles

- Les profils radar (SEG-Y, pile de tranches) et Ferroscan demanderont du code : lecteur du format,
  conversion temps → profondeur, paramètres propres. Aucun fichier d'exemple n'est disponible.
- Les paramètres exposés sont ceux des ultrasons ; un profil `gpr` ou `ferroscan` n'ajoute pas
  seul la permittivité ou le diamètre de barre.
