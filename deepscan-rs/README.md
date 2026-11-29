# DeepScan 2

Lecture, validation, affichage et export de C-scans ultrasons (Mantis, OmniScan).
Cœur en **Rust**, interface en **TypeScript** dans le webview du système avec **Tauri 2**
(WebView2 sous Windows, WebKitGTK sous Linux, WKWebView sous macOS).

## Construire l'installateur Windows

Prérequis sur le poste de construction :

- [Rust](https://rustup.rs) (chaîne `x86_64-pc-windows-msvc`) ;
- [Node.js](https://nodejs.org) 20 ou plus récent ;
- Visual Studio Build Tools, charge de travail « Développement Desktop en C++ ».

```powershell
# Essai local : version inchangée, rien n'est publié
powershell -ExecutionPolicy Bypass -File scripts\build-installer.ps1 -SansPublication

# Nouvelle version : incrément, construction et mise à jour de DeepScan-Releases
powershell -ExecutionPolicy Bypass -File scripts\build-installer.ps1
```

**Sans `-SansPublication`, le script publie.** Décrire d'abord les nouveautés dans
`docs/nouveautes.md`. Le détail est dans [Publier une version](../wiki/Publier-une-version.md).

| Option | Effet |
| --- | --- |
| `-Mineure`, `-Majeure` | incrémente le 2e ou le 1er chiffre au lieu du 3e |
| `-GarderVersion` | reconstruit et republie la version courante |
| `-SansPublication` | construction d'essai |
| `-PublierSources` | envoie aussi le dépôt des sources après publication |
| `-SkipTests` | sans les tests (avec `-SansPublication` seulement) |
| `-Msi` | produit aussi un paquet MSI |
| `-OfflineWebView2` | embarque WebView2 pour les postes sans Internet (environ 130 Mo de plus) |

L'installateur et son empreinte SHA-256 arrivent dans `installateur\`. La première construction
télécharge les dépendances et les outils NSIS : elle demande une connexion.

L'installation se fait pour l'utilisateur courant, sans droits d'administrateur. Elle contient
l'application et `deepscan-cli.exe`, dans le même dossier. WebView2 est présent sur Windows 11 ;
sinon l'installateur le télécharge, sauf avec `-OfflineWebView2`.

**L'installateur n'est pas signé** : Windows SmartScreen affiche un avertissement. Une diffusion
large demande un certificat de signature de code
([documentation Tauri](https://tauri.app/distribute/sign/windows/)).

## Développement

```powershell
npm ci
npm run dev                        # application avec rechargement à chaud
npm run ui:build                   # à faire une fois avant les tests de tout l'espace de travail
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo run -p deepscan-cli -- --help
```

### Contrôle des exports STEP

L'application écrit le STEP elle-même, sans OpenCascade. Les tests contrôlent la structure des
fichiers, les références internes et le passage de la surface par les mesures. Ils ne contrôlent
pas la validité géométrique B-Rep : après toute modification de
`crates/core/src/export/step.rs`, ouvrir une surface et un solide dans un logiciel CAO et
vérifier qu'ils sont reconnus sans réparation.

## Linux et macOS

Le code ne contient aucune dépendance à Windows en dehors du script d'installation et du réglage
WebView2. Sur le système visé :

```sh
sh scripts/build.sh      # deb et AppImage sous Linux ; app et dmg sous macOS
```

**Aucune construction Linux ou macOS n'a encore été essayée.** Points à contrôler au premier portage :

- les dépendances système de WebKitGTK sous Linux (listées en tête de `scripts/build.sh`) ;
- le rendu des canvas et de la vue 3D (WebGL), qui diffère d'un moteur web à l'autre ;
- la signature et la notarisation de l'application sous macOS ;
- les chemins des données utilisateur : `~/.local/share/DeepScan` sous Linux,
  `~/Library/Application Support/DeepScan` sous macOS.

## Organisation

```text
crates/core/        cœur sans interface : lecture, validation, traitements, exports
  assets/           profils YAML, palettes, messages
crates/cli/         ligne de commande deepscan-cli
src-tauri/          application Tauri : commandes appelées par l'interface
ui/                 interface TypeScript ; textes dans src/locales/fr.json
scripts/            construction, version et publication
testdata/           fichiers de référence
```

## Limites connues

- STEP : la topologie fermée des solides est contrôlée, mais le fichier n'est pas relu par un
  noyau CAO.
- Vue 3D du rapport : calculée par le processeur, y compris en ligne de commande ; léger ombrage,
  sans repère d'axes.
- Textes : interface dans `fr.json`, messages de validation dans `messages_fr.yaml` ; les libellés
  du rapport PDF restent dans `export/pdf.rs`.

## Documentation

- [Guide utilisateur](docs/guide_utilisateur.md)
- [Ajouter un profil de scanner](docs/ajouter_un_profil.md)
