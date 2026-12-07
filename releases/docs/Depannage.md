# En cas de problème

| Situation | Que faire |
| --- | --- |
| Fichier refusé, code P01 ou P02 | l'en-tête ne désigne aucun profil, ou plusieurs. Vérifier l'export du scanner, ou choisir le **Profil** avant d'ouvrir |
| Fichier refusé, codes V01 à V05 | en-tête, dimensions ou pas incohérents : refaire l'export depuis le logiciel du scanner |
| Avertissement V07 ou V08 | des valeurs sortent de la plage possible ou attendue : les examiner avant d'exploiter le relevé |
| La pièce paraît plate en 3D | augmenter l'exagération verticale |
| Les couleurs 3D diffèrent de la légende | choisir le mode **Couleurs exactes** |
| La section de coupe reste ouverte | cocher **Solide** |
| L'application ne démarre pas | vérifier que Microsoft Edge WebView2 est installé |

## Journal

`%LOCALAPPDATA%\DeepScan\logs\deepscan.log`. Le joindre à un signalement, après avoir vérifié qu'il
ne contient pas de nom de fichier ou de chemin confidentiel.

## Limites connues

- Les radars à béton et les Ferroscan ne sont pas pris en charge.
- Les fichiers STEP ne sont pas relus par un noyau CAO à l'export.
- La vue 3D du rapport PDF ne reprend ni le plan de coupe ni la perspective de l'écran.
- Aucune version Linux ou macOS n'est livrée.
