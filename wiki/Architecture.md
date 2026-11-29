# Architecture

Application Windows en **Rust** et **TypeScript**, interface affichée dans le WebView du système avec
**Tauri 2**.

```text
fichier texte ─► lecture ─► validation ─► CScan (grille immuable)
                    ▲            ▲              │
                  profils YAML ──┘              ▼
                                    traitements ─► interface Tauri
                                                ─► deepscan-cli
                                                ─► exports et rapport
```

Une fois validée, la grille n'est plus modifiée. L'interface, la ligne de commande et les exports
lisent les mêmes valeurs.

## Dossiers de `deepscan-rs/`

| Dossier | Rôle |
| --- | --- |
| `crates/core/` | cœur sans interface ni API propre à un système |
| `crates/core/assets/` | profils YAML, palettes, messages de validation |
| `crates/cli/` | ligne de commande `deepscan-cli` |
| `src-tauri/` | application de bureau ; `src/commands.rs` expose le cœur à l'interface |
| `ui/` | interface TypeScript ; textes dans `src/locales/fr.json` |
| `scripts/` | construction, version et publication |
| `docs/` | guides, nouveautés et pages publiées |
| `testdata/` | fichiers et images de référence |

## Modules du cœur

| Module | Rôle |
| --- | --- |
| `textio`, `reader` | décodage, en-tête, matrice |
| `profile` | profils et détection |
| `validation` | rapport de validation |
| `model` | le C-scan validé |
| `settings` | réglages et préréglages JSON |
| `palette` | palettes `.xml` et `.pal` |
| `processing` | couleurs, statistiques, isolignes, surface 3D |
| `export` | images, CSV, JSON, PDF, OBJ, STL, STEP |

## Entre l'interface et le cœur

L'interface appelle des commandes Tauri (`src-tauri/src/commands.rs`) : `startup`, `open_file`,
`grid`, `view`, `pixels`, `statistics`, `mesh`, `default_settings`, `save_preset`, `load_preset`,
`check_palette`, `export`, `report`, `save_png`, `capture_done`.

Les grilles, les pixels et les maillages passent en binaire. Le maillage contient le nombre de
sommets et de triangles, les positions, les couleurs RGBA et les indices.

## Principes

- Un fichier invalide ne doit jamais arrêter l'application : la lecture rend toujours un rapport.
- Un défaut interne d'une commande devient un message.
- Les exports portent le nom de la source, son empreinte SHA-256, le profil et les réglages.
- La politique de sécurité du contenu (CSP) de l'interface est stricte.
