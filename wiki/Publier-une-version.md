# Publier une version

| Emplacement dans [DeepScan](https://github.com/Postman78000/DeepScan) | Contenu | Mise à jour |
| --- | --- | --- |
| [Releases GitHub](https://github.com/Postman78000/DeepScan/releases) | installateur et empreinte de chaque version | à chaque version construite |
| [releases/](https://github.com/Postman78000/DeepScan/tree/main/releases) | page dédiée : nouveautés, historique, documentation des utilisateurs | à chaque version construite |
| le reste du dépôt | sources et documentation technique | **à la demande** |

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
4. Publie (`scripts/publication.mjs`) : depuis une copie temporaire de la branche `main` de
   GitHub, il réécrit `releases/` (page d'accueil avec les nouveautés de la **dernière** version,
   `CHANGELOG.md`, documentation) et envoie ce seul commit ; puis il crée la release GitHub
   `v<version>` avec l'installateur et son empreinte.
5. Vide `docs/nouveautes.md`.

Si la publication échoue, l'installateur est conservé : corriger la cause, puis relancer avec
`-GarderVersion`. Si les nouveautés avaient déjà été publiées, elles sont reprises de la release.

L'installateur n'est pas enregistré dans git : il est distribué par la release seulement.

Les pages de `releases/` sont générées : modifier leurs sources dans
`deepscan-rs/docs/publication/` et `deepscan-rs/docs/guide_utilisateur.md`.

La publication ajoute un commit sur `main` côté GitHub : faire `git pull --rebase` avant de
travailler à nouveau sur `main` (`publier-sources.ps1` le fait lui-même).

L'étiquette `v<version>` désigne ce commit. Les archives « Source code » de la release
contiennent donc les sources présentes sur GitHub à ce moment, qui ne sont pas forcément celles
de l'installateur.

## Mettre à jour les sources

Sur demande seulement, pendant une publication avec `-PublierSources`, ou à part :

```powershell
powershell -ExecutionPolicy Bypass -File scripts\publier-sources.ps1 -Message "…"
```

Le script valide **toutes** les modifications non exclues par `.gitignore`, envoie la branche
courante et met à jour le wiki s'il existe. Le changement de version n'est donc enregistré dans
les sources qu'à ce moment.

## Prévisualiser sans publier

```powershell
node scripts\publication.mjs release --version 2.1.0 --fichier <installateur> --simulation <dossier>
```

La version doit être nouvelle ou égale à la dernière publiée, et les nouveautés décrites.

## Wiki GitHub

Un dépôt privé n'a de wiki qu'avec un abonnement GitHub qui l'autorise. Le dépôt du wiki n'existe
en outre qu'après la création d'une première page sur le site. Le wiki est réservé à la
documentation technique. En attendant, les pages sont consultables dans les fichiers : `wiki/`
pour la technique, `releases/docs/` pour les utilisateurs.
