# Tests et recette

## Tests automatiques

`cargo test --workspace` exécute les tests du cœur (`crates/core/tests/`) :

- lecture : fichiers de référence et variantes (séparateurs, encodages, en-têtes, jetons) ;
- traitements : couleurs, statistiques, isolignes, surfaces, préréglages, profils ;
- exports : carte comparée au pixel près aux images de `testdata/reference/`, formats, provenance,
  structure des fichiers STEP, rapports PDF.

La vérification des types TypeScript a lieu à la construction de l'interface. L'interface n'a pas de
tests unitaires, et la couverture des tests n'est pas mesurée.

## Contrôle automatique de l'application

```powershell
deepscan.exe <fichier> --capture <dossier>
```

L'application applique des réglages par programme, enregistre des images de la carte et de la vue 3D
et un `compte_rendu.txt`, puis se ferme. Code de sortie différent de 0 en cas d'erreur.

Pour tester de vrais clics, lancer l'application avec la variable
`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9333` et la piloter par le protocole
de débogage de WebView2.

## Recette manuelle

- Comparer l'orientation et quelques valeurs avec les logiciels Mantis et OmniScan.
- Ouvrir un STEP surface et un STEP solide dans un logiciel CAO.
- Essayer l'installateur sur un poste sans outils de développement.
- Essayer les fenêtres d'ouverture, d'export et de rapport, et le glisser-déposer.
