# Installer DeepScan

## Télécharger

Prendre le fichier `DeepScan_<version>_x64-setup.exe` de la dernière
[release](https://github.com/Postman78000/DeepScan-Releases/releases/latest). Il est aussi dans le
dossier `installateur/` du dépôt.

## Vérifier le fichier

L'installateur n'est pas signé. Avant de l'exécuter, comparer son empreinte à celle du fichier
`.sha256` publié avec lui :

```powershell
Get-FileHash .\DeepScan_<version>_x64-setup.exe -Algorithm SHA256
```

Les deux suites de caractères doivent être identiques (la casse ne compte pas). Sinon, ne pas
exécuter le fichier.

## Installer

Lancer le fichier. Windows SmartScreen affiche un avertissement : après avoir vérifié l'empreinte,
choisir **Informations complémentaires**, puis **Exécuter quand même**. Les règles de votre
organisation peuvent l'interdire ; s'adresser alors au service informatique.

- L'installation se fait pour l'utilisateur courant, sans droits d'administrateur, par défaut dans
  `%LOCALAPPDATA%\DeepScan\`.
- Elle contient l'application et la ligne de commande `deepscan-cli.exe`.
- Sans WebView2, l'installateur le télécharge : une connexion à Internet est alors nécessaire.

## Mettre à jour

Fermer DeepScan, puis lancer l'installateur de la nouvelle version.

## Désinstaller

Depuis **Paramètres › Applications** de Windows. Les journaux et les profils ajoutés dans
`%LOCALAPPDATA%\DeepScan\` sont conservés.
