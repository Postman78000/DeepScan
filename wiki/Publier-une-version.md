# Publier une version

| Dépôt | Contenu | Mise à jour |
| --- | --- | --- |
| [DeepScan](https://github.com/Postman78000/DeepScan) | sources et documentation technique | **à la demande** |
| [DeepScan-Releases](https://github.com/Postman78000/DeepScan-Releases) | installateur, nouveautés, documentation des utilisateurs | à chaque version construite |

## Étapes

1. Décrire les nouveautés dans `deepscan-rs/docs/nouveautes.md`, une ligne par élément,
   commençant par `- Évolution :` ou `- Correction :`.
2. Lancer le script, depuis `deepscan-rs/` :

   ```powershell
   powershell -ExecutionPolicy Bypass -File scripts\build-installer.ps1
   ```

| Option | Version obtenue à partir de 2.3.4 |
| --- | --- |
| (aucune) | 2.3.5 |
| `-Mineure` | 2.4.0 |
| `-Majeure` | 3.0.0 |
| `-GarderVersion` | 2.3.4 : reconstruit et republie la version courante |

## Ce que fait le script

1. Contrôle **avant** de construire les droits GitHub et les nouveautés : liste vide ou déjà
   publiée, refus.
2. Applique la version à `Cargo.toml`, `Cargo.lock`, `package.json`, `package-lock.json` et
   `tauri.conf.json` (`scripts/version.mjs`).
3. Teste et construit. En cas d'échec, la version précédente est rétablie.
4. Met à jour `DeepScan-Releases` (`scripts/publication.mjs`) : installateur et empreinte dans
   `installateur/`, page d'accueil avec les nouveautés de la **dernière** version, `CHANGELOG.md`,
   documentation, release GitHub `v<version>` et wiki s'il existe.
5. Vide `docs/nouveautes.md`.

Si la publication échoue, l'installateur est conservé : corriger la cause, puis relancer avec
`-GarderVersion`. Si les nouveautés avaient déjà été publiées, elles sont reprises de la release.

Le dossier `installateur/` du dépôt ne contient que la dernière version, mais l'historique git
conserve les précédentes : le dépôt grossit d'environ 3 Mo par version.

## Mettre à jour les sources

Sur demande seulement, pendant une publication avec `-PublierSources`, ou à part :

```powershell
powershell -ExecutionPolicy Bypass -File scripts\publier-sources.ps1 -Message "…"
```

Le script valide **toutes** les modifications non exclues par `.gitignore`, envoie la branche
courante et met à jour le wiki des sources s'il existe. Le changement de version n'est donc
enregistré dans les sources qu'à ce moment.

## Prévisualiser sans publier

```powershell
node scripts\publication.mjs release --version 2.1.0 --fichier <installateur> --simulation <dossier>
```

La version doit être nouvelle ou égale à la dernière publiée, et les nouveautés décrites.

## Wiki GitHub

Un dépôt privé n'a de wiki qu'avec un abonnement GitHub qui l'autorise. Le dépôt du wiki n'existe
en outre qu'après la création d'une première page sur le site. En attendant, les mêmes pages sont
consultables dans les fichiers : `wiki/` ici, `docs/` dans DeepScan-Releases.
