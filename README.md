# DeepScan

**Lire, contrôler, visualiser et exporter des C-scans à ultrasons.**

## ⬇️ Dernière version : 2.0.0 — 29 novembre 2026

- **[Télécharger DeepScan_2.0.0_x64-setup.exe](https://github.com/Postman78000/DeepScan-Releases/releases/download/v2.0.0/DeepScan_2.0.0_x64-setup.exe)** ([empreinte SHA-256](https://github.com/Postman78000/DeepScan-Releases/releases/download/v2.0.0/DeepScan_2.0.0_x64-setup.exe.sha256))
- [Page de la release](https://github.com/Postman78000/DeepScan-Releases/releases/tag/v2.0.0) · [Installer](docs/Installation.md) · [Documentation](docs/Home.md)

## 🆕 Nouveautés de la version 2.0.0

### Évolutions

- première version livrée de DeepScan pour Windows, avec installateur sans droits d'administrateur.
- lecture et validation des C-scans à ultrasons Mantis (profondeur) et OmniScan (épaisseur, amplitude), avec reconnaissance du scanner d'après l'en-tête.
- carte 2D à l'échelle avec seuils d'alerte, isolignes, coupes, zones de statistiques et histogramme.
- vue 3D avec cube de navigation, quatre modes d'affichage, projection avec ou sans perspective, grille, mesure par double-clic et plan de coupe hachuré.
- exports PNG, TIFF, JPEG, CSV, JSON, OBJ, STL et STEP, et rapport PDF.
- ligne de commande deepscan-cli pour valider, convertir et produire des rapports par lot.

Historique : voir [CHANGELOG.md](CHANGELOG.md).

---

## Le logiciel

DeepScan est une application Windows pour exploiter les relevés **C-scan** à ultrasons : une vue de
dessus où chaque point porte une profondeur, une épaisseur ou une amplitude. Elle vérifie le
fichier avant de l'afficher, signale les anomalies et produit images, maillages, fichiers CAO et
rapports.

![Carte 2D avec isolignes, statistiques et histogramme](docs/images/carte-2d.png)

*Les captures montrent un relevé fictif, créé pour la démonstration.*

### Scanners reconnus

| Scanner | Grandeur |
| --- | --- |
| Mantis | profondeur (mm) |
| OmniScan | épaisseur (mm) |
| OmniScan | amplitude (%) |

Le scanner est reconnu d'après l'en-tête du fichier. Un format inconnu est refusé. D'autres formats
texte peuvent être décrits par un fichier de profil.

### Ce que vous pouvez faire

- **Contrôler** le fichier : dimensions, pas, plages physiques, saturation, cellules sans mesure.
- **Analyser en 2D** : palettes, jusqu'à trois seuils d'alerte, isolignes, coupes, statistiques par zone.
- **Voir en 3D** : cube de navigation, perspective au choix, plan de coupe, mesure par double-clic.
- **Exporter** : PNG, TIFF, JPEG, CSV, JSON, OBJ, STL, STEP (surface ou solide).
- **Rendre compte** : rapport PDF avec carte, vue 3D, statistiques, observations et zones d'intérêt.
- **Traiter par lot** avec la ligne de commande `deepscan-cli`.

![Vue 3D avec cube de navigation](docs/images/vue-3d.png)

![Plan de coupe sur un solide : la section est hachurée](docs/images/plan-de-coupe.png)

### Configuration

Windows 10 ou 11, 64 bits, avec Microsoft Edge WebView2 (présent sur Windows 11 ; l'installateur le
télécharge s'il manque). L'installation ne demande pas de droits d'administrateur.

> **L'installateur n'est pas signé** : Windows SmartScreen affiche un avertissement. Vérifiez
> l'empreinte SHA-256 du fichier téléchargé avant de l'exécuter, comme l'explique la page
> [Installer](docs/Installation.md).

### À savoir

- Les fichiers STEP ne sont pas relus par un logiciel CAO à chaque export : vérifiez-les à leur ouverture.
- Les valeurs obtenues en bouchant les zones sans mesure sont calculées, elles ne sont pas mesurées.
- La comparaison des résultats avec les logiciels des constructeurs reste à faire par l'utilisateur.

## Documentation

- [Installer](docs/Installation.md)
- [Prise en main](docs/Prise-en-main.md)
- [Guide utilisateur complet](docs/Guide-utilisateur.md)
- [Ligne de commande](docs/Ligne-de-commande.md)
- [En cas de problème](docs/Depannage.md)
