# Traitements et exports

## Traitements (`crates/core/src/processing/`)

| Fichier | Contenu |
| --- | --- |
| `colors.rs` | grandeur affichée, plage de couleurs, seuils (le plus sévère donne la couleur) |
| `statistics.rs` | statistiques et histogramme, sur la carte ou un rectangle |
| `isolines.rs` | « marching squares » ; les zones sans mesure ne sont pas franchies |
| `surface.rs` | maillage avec trous ou solide fermé ; les contacts en un seul sommet sont retirés pour garder un volume étanche |

## STEP

`export/step.rs` écrit un STEP AP214 en B-Rep **sans bibliothèque CAO** :

- surface B-spline de paramètres (u, v) = (Scan, Index) en mm ;
- contours le long d'isocourbes, avec courbes paramétriques ;
- parois et base planes, arêtes partagées ; la fermeture topologique des solides est contrôlée ;
- degré 1 par défaut. Le degré 3 passe par les mesures mais **dépasse fortement** aux marches abruptes.

La validité géométrique B-Rep n'est **pas** vérifiée automatiquement. Après toute modification,
ouvrir une surface et un solide dans un logiciel CAO.

## Maillages, tableaux, images

OBJ et MTL colorés, STL binaire (provenance dans un fichier `.stl.meta.json`), CSV français ou
anglais avec BOM, JSON au schéma versionné, PNG, TIFF et JPEG aux proportions exactes. En 3D, les
hauteurs exportées sont en mm réels, sans exagération.

## Rapport PDF

`export/pdf.rs` compose le rapport. Sa vue 3D est calculée par le processeur
(`export/raster3d.rs`) : elle est disponible en ligne de commande, mais ne reprend pas les réglages
de la vue interactive. Les libellés du rapport sont encore dans le code.
