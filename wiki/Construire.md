# Construire

## Prérequis (Windows)

- Rust, chaîne `x86_64-pc-windows-msvc` ;
- Node.js 20 ou plus récent ;
- Visual Studio Build Tools, charge de travail « Développement Desktop en C++ » ;
- pour publier : git et GitHub CLI connecté (`gh auth login`).

## Développer

Dans `deepscan-rs/` :

```powershell
npm ci
npm run dev
npm run ui:build                 # une fois avant les tests de tout l'espace de travail
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```

## Construire l'installateur

| But | Commande |
| --- | --- |
| Essai local, sans changer la version ni publier | `scripts\build-installer.ps1 -SansPublication` |
| Nouvelle version publiée | voir [Publier une version](Publier-une-version.md) |

Les lancer avec `powershell -ExecutionPolicy Bypass -File …`.

Options : `-Msi` (paquet MSI en plus), `-OfflineWebView2` (WebView2 embarqué, environ 130 Mo de
plus ; un fichier de plus de 100 Mo ne peut pas être validé dans un dépôt GitHub), `-SkipTests`
(essais seulement).

Le script remplace les chemins du poste de construction dans les exécutables, puis vérifie que le
chemin du profil Windows n'y figure plus.

## Journal et profils de l'utilisateur

`%LOCALAPPDATA%\DeepScan\logs\deepscan.log` et `%LOCALAPPDATA%\DeepScan\profiles\`.
