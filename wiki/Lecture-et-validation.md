# Lecture et validation

La lecture suit cinq étapes : **décodage**, **en-tête**, **profil**, **matrice**, **cohérence**
(`crates/core/src/reader.rs`). `load_cscan` ne retourne jamais d'erreur au sens de Rust : le
résultat contient toujours un rapport, et un C-scan seulement si le fichier est accepté.

## Profils livrés

| Identifiant | Reconnaissance | Origine des axes | Première ligne |
| --- | --- | --- | --- |
| `mantis_depth` | clé `ScanQty (sample)` | `ScanStart`, `IndexStart` | Index le plus haut |
| `omniscan_thickness` | `Scan Qty.(sample)`, `Type` contenant « Thickness » | étiquettes d'axe | Index le plus haut |
| `omniscan_amplitude` | `Scan Qty.(sample)`, `Type` contenant « Amplitude » | étiquettes d'axe | Index le plus haut |

## Règles à préserver

- Le scanner est reconnu d'après l'en-tête, **jamais d'après le nom du fichier**.
- Un format inconnu est refusé ; il n'est pas traité comme un format par défaut.
- Les amplitudes négatives sont des mesures : elles sont conservées.
- La grandeur Mantis est une profondeur en mm.
- Les lignes et colonnes vides sont conservées : les supprimer décalerait les coordonnées.
- Une même plage sert à la carte, à la légende et aux exports.

## Messages

Les codes (P, E, V) et leur signification figurent dans le [guide utilisateur](Guide-utilisateur.md).
Leurs textes sont dans `crates/core/assets/messages_fr.yaml`. Les seuils de certains contrôles se
règlent par profil (`tolerances`).

Pour un nouveau format, voir [Ajouter un profil](Ajouter-un-profil.md).
