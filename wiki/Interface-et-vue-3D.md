# Interface et vue 3D

TypeScript sans bibliothèque d'interface ; Vite pour la construction.

| Fichier de `ui/src/` | Rôle |
| --- | --- |
| `main.ts` | fenêtre, actions, contrôle automatique |
| `panel.ts`, `dialogs.ts` | paramètres, boîtes de dialogue |
| `map.ts`, `charts.ts` | carte 2D (canvas), légende, histogramme, coupe |
| `view3d/surface.ts` | scène three.js, caméra, affichage, coupe, mesure |
| `view3d/viewcube.ts` | cube de navigation en SVG |
| `view3d/grid.ts` | grille adaptative (shader) |
| `view3d/section.ts` | section hachurée par tampon de stencil |
| `view3d/page.ts` | commandes de l'onglet 3D |

La vue 3D est inspirée de celle de Forma.3D.

## Points d'attention

- L'axe Z reste vertical. Une vue exactement verticale est inclinée d'un angle invisible.
- Les couleurs reçues du cœur sont celles de la carte : pas de conversion colorimétrique ni de
  correction des tons. Le mode « Couleurs exactes » n'applique aucun éclairage.
- Les hachures de coupe sont grises pour ne pas se confondre avec la palette.
- La section fermée demande un solide étanche.
- Le rendu n'est recalculé que lorsque quelque chose change.
- Les canvas ne doivent pas influencer la mise en page (`contain: size` ou position absolue).

![Plan de coupe](images/plan-de-coupe.png)
