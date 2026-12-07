# Ligne de commande

`deepscan-cli.exe` est installé avec l'application, par défaut dans `%LOCALAPPDATA%\DeepScan\`.

| Commande | Rôle |
| --- | --- |
| `validate` | contrôler des fichiers ; `--json DOSSIER` écrit un rapport par fichier |
| `render` | produire la carte en image (`--format png`, `tiff` ou `jpg` ; `--ppm` : pixels par mm) |
| `export` | `--format` parmi `png,tiff,jpg,csv,json,obj,stl,step` |
| `report` | produire un rapport PDF |
| `profiles` | lister les profils disponibles |

Chaque commande accepte plusieurs fichiers. `--help` après une commande liste ses options.

## Exemples

```powershell
cd "$env:LOCALAPPDATA\DeepScan"
.\deepscan-cli.exe validate C:\releves\piece.txt --json C:\releves\controle
.\deepscan-cli.exe render C:\releves\piece.txt --threshold below:2.5:#ff0000 --isolines 5 -o C:\releves\images
.\deepscan-cli.exe export C:\releves\piece.txt --format stl,step --solid -o C:\releves\3d
.\deepscan-cli.exe report C:\releves\piece.txt --number R-001 --region "10,60,20,40:zone à surveiller"
```

## Options de présentation

| Option | Effet |
| --- | --- |
| `--palette` | nom d'une palette fournie, ou fichier `.xml` ou `.pal` |
| `--range auto` ou `header` ; `--min`, `--max` | plage de couleurs |
| `--threshold below:2.5` ou `above:6` | seuil d'alerte, couleur facultative, trois au plus |
| `--nominal`, `--loss` | perte d'épaisseur |
| `--isolines N`, `--levels "2;2.5;4"` | isolignes |
| `--crop` | recadrer sur la zone mesurée |
| `--preset` | préréglage enregistré depuis l'application |

Pour le STL, l'OBJ et le STEP : `--solid` ferme le volume, `--fill-holes` bouche les zones sans
mesure avec des valeurs **calculées**, `--step-degree 3` lisse la surface mais peut dépasser les
mesures.

## Codes de sortie

`0` : succès. `1` : au moins un fichier refusé. `2` : erreur d'usage ou d'export.
