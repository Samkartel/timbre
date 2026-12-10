Première version publique. Le fichier à télécharger est `Timbre-v0.1.0.exe` : il se lance directement, sans installation et sans droits administrateur.

**Ce qu'elle fait**

- un QR code par ligne, aperçu immédiat, correction L / M / Q / H
- modèles prêts : URL, Wi-Fi, e-mail, téléphone, SMS
- export **PNG** (256 à 2048 px) et **SVG** vectoriel
- **planche d'étiquettes A4 en PDF vectoriel** : 3×8, 4×10, 2×7 ou grille libre, marges, écart, taille du QR, légendes, pagination
- import d'une liste `.txt` par glisser-déposer
- sept langues : français (par défaut), allemand, anglais, espagnol, italien, portugais, néerlandais
- réglages : niveau par défaut, taille PNG, ouverture automatique, taille d'interface 90–130 %
- ligne de commande : `--planche liste.txt planche.pdf`, `--png "texte" code.png`, `--vue planche`

**Vérifications**

- 9 tests automatisés (encodage, SVG, PNG, zone de silence, géométrie de la planche, PDF relu) : tous verts
- aucune connexion réseau ouverte par l'application
- planche d'exemple dans `docs/exemple-planche.pdf`
- Windows 10/11 64 bits, exécutable non signé (SmartScreen : « Informations complémentaires » puis « Exécuter quand même »)

**SHA-256** : `b1bcb2f21d7fa601377401ba0032b7e66a01c641cb383de6b5e2d5e6d1a2e74c`
