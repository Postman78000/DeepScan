# Porter sur Linux et macOS

Tauri utilise WebKitGTK sous Linux et WKWebView sous macOS. Le code est prévu pour être portable,
mais **aucune construction Linux ou macOS n'a été essayée**.

Sur le système visé, dans `deepscan-rs/` :

```sh
sh scripts/build.sh      # deb et AppImage sous Linux ; app et dmg sous macOS
```

## À contrôler au premier portage

- les dépendances système de WebKitGTK (listées en tête de `scripts/build.sh`) ;
- le rendu des canvas et de la vue 3D (WebGL, tampon de stencil de la coupe) ;
- la signature et la notarisation sous macOS ;
- les dossiers de données : `~/.local/share/DeepScan` sous Linux,
  `~/Library/Application Support/DeepScan` sous macOS ;
- les scripts de version et de publication : `build.sh` ne les appelle pas.
