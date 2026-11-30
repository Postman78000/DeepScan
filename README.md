# DeepScan

**Lire, contrôler, visualiser et exporter des C-scans à ultrasons** (Mantis, OmniScan).
Application Windows en Rust et TypeScript avec Tauri 2, et ligne de commande.

**Pour installer le logiciel, voir la page [Versions et téléchargement](releases/README.md)** :
installateur, nouveautés de la dernière version et documentation des utilisateurs.

![Vue 3D](wiki/images/vue-3d.png)

*Les captures montrent un relevé fictif.*

## Fonctions

- Validation du fichier d'après des **profils** de scanners, avec messages classés.
- Carte 2D à l'échelle : seuils d'alerte, isolignes, coupes, statistiques.
- Vue 3D : cube de navigation, modes d'affichage, perspective, grille, plan de coupe.
- Exports PNG, TIFF, JPEG, CSV, JSON, OBJ, STL, STEP ; rapport PDF.
- Ligne de commande `deepscan-cli` pour le traitement par lot.

![Carte 2D](wiki/images/carte-2d.png)

## Documentation

| Sujet | Page |
| --- | --- |
| Documentation technique | [wiki/](wiki/Home.md) |
| Architecture | [Architecture](wiki/Architecture.md) |
| Construire | [Construire](wiki/Construire.md) |
| Publier une version | [Publier une version](wiki/Publier-une-version.md) |
| Utiliser le logiciel | [Guide utilisateur](wiki/Guide-utilisateur.md) |
| Cahier des charges | [DeepScan — Cahier des charges](<DeepScan — Cahier des charges.md>) |

## Démarrage rapide

```powershell
cd deepscan-rs
powershell -ExecutionPolicy Bypass -File scripts\build-installer.ps1 -SansPublication
```

L'installateur arrive dans `deepscan-rs\installateur\`. Prérequis : voir
[Construire](wiki/Construire.md).

## Organisation

| Dossier | Contenu |
| --- | --- |
| `deepscan-rs/` | le programme : cœur, ligne de commande, application, interface, scripts |
| `releases/` | page des versions et documentation des utilisateurs, générée à chaque publication |
| `wiki/` | documentation technique |

## Licence

Voir le fichier [LICENSE](LICENSE).
