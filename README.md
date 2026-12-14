# Timbre

**Des QR codes nets et des planches d'étiquettes prêtes à imprimer — sur ton ordinateur, sans compte.**

Un seul `.exe`, aucun réseau, aucune inscription. Tu écris une ligne, tu obtiens un QR code ;
tu colles une liste, tu obtiens une planche A4 à découper.

![Écran QR codes de Timbre](docs/apercu-qr.png)

## Télécharger et installer

**Lien direct : [Timbre-v0.1.0.exe](https://github.com/Samkartel/timbre/releases/download/v0.1.0/Timbre-v0.1.0.exe)** (4,1 Mo, Windows 10/11 64 bits).

> **Le bouton vert « Code → Download ZIP » télécharge le code source.** Ce ZIP contient bien
> `Timbre.exe` à sa racine, mais ce n'est pas la voie recommandée. Pour l'application seule,
> prends le lien direct ci-dessus, ou `Timbre-0.1.0-windows.zip` dans
> **[Releases](../../releases/latest)** (l'exécutable + ce README + la licence).

1. Télécharge `Timbre-v0.1.0.exe`.
2. Pose-le où tu veux, double-clique. **Aucune installation, aucun droit administrateur.**
3. Windows peut afficher SmartScreen (exécutable non signé) : **Informations complémentaires**
   puis **Exécuter quand même**.

Pour désinstaller : supprime l'exécutable, et `%APPDATA%\Timbre` si tu veux aussi effacer les réglages.

## Ce qu'il fait

| Fonction | Détail |
|---|---|
| **QR codes** | une ligne de texte par QR code, aperçu en direct, niveaux L / M / Q / H |
| **Modèles** | boutons URL, Wi-Fi, e-mail, téléphone, SMS qui insèrent la bonne syntaxe |
| **Export PNG** | 256, 512, 1024 ou 2048 px, net à toutes les tailles |
| **Export SVG** | vectoriel, quelques Ko, parfait pour l'impression |
| **Planche d'étiquettes** | PDF A4 vectoriel, 3×8 / 4×10 / 2×7 ou grille personnalisée |
| **Légendes** | le texte de chaque ligne, raccourci, sous le QR |
| **Liste importée** | dépose un `.txt` (une ligne = un QR), il remplit tout |

Chaque module du QR est un rectangle dans le PDF : pas d'image, pas de flou, et une planche
de 24 étiquettes pèse quelques dizaines de Ko.

![Aperçu de la planche A4](docs/apercu-planche.png)

Un exemple de planche générée est dans [`docs/exemple-planche.pdf`](docs/exemple-planche.pdf)
(7 lignes → 1 page).

## Réglages

- **Langue** : français, allemand, anglais, espagnol, italien, portugais, néerlandais.
- **Niveau de correction** par défaut, taille PNG par défaut.
- **Ouvrir le fichier à la fin**, taille de l'interface 90–130 %.
- **Réinitialiser les réglages**.
- **À propos** : version, licence, aucun réseau.

![Réglages de Timbre](docs/apercu-reglages.png)

Réglages enregistrés dans `%APPDATA%\Timbre\reglages.txt` — lignes lisibles, rien d'autre.

## Vie privée

- Pas de télémétrie, pas de mise à jour silencieuse, pas de compte.
- **Aucune connexion réseau** : les QR sont calculés en mémoire par le code Rust embarqué.
- Le seul fichier écrit en dehors de tes exports est le fichier de réglages.

## Construire

Prérequis : [Rust](https://rustup.rs) 1.85+, et un linker (Visual Studio Build Tools « C++ »
ou MinGW-w64).

```bash
cargo build --release
# -> target/release/timbre.exe
```

Avec MinGW :

```bash
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
```

Tests (encodage, SVG, PNG, géométrie de la planche, PDF relu) :

```bash
cargo test
```

## Comment c'est fait

Rust pur : [`eframe`/`egui`](https://github.com/emilk/egui) pour l'interface,
[`qrcode`](https://github.com/kennytm/qrcode-rust) pour la matrice,
[`png`](https://github.com/image-rs/image-png) pour l'export image,
[`lopdf`](https://github.com/j-f-liu/lopdf) pour les planches.
Police [Archivo](https://github.com/Omnibus-Type/Archivo) (OFL) embarquée.
L'interface suit le style « Papier ».

## Licence

MIT — utilise-le, modifie-le, redistribue-le, vends-le si tu veux.
