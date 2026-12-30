# Game Pulse

Moniteur de performances pour joueurs sur Windows, au look « gamer » : jauges néon animées, courbes lumineuses, six thèmes de couleurs, trois façades et un petit affichage qui reste au-dessus du jeu.

Il répond à la question : **« qu'est-ce qui fait ramer mon jeu ? »**

Écrit en **Rust** : un seul fichier `GamePulse.exe` d'environ 5 Mo, sans installation, qui consomme moins de 1 % du processeur au repos.

## Ce qu'il fait

- **Jauges** : processeur, carte graphique, mémoire, mémoire vidéo, température de la carte graphique. La couleur change avec la charge.
- **Courbes** des deux dernières minutes (CPU, GPU, RAM).
- **Top processus** : les programmes les plus gourmands en processeur (les processus du même nom sont regroupés).
- **Indicateurs** : puissance, fréquence et ventilateur de la carte graphique, fréquence du processeur, disque, réseau.
- **Diagnostic** en français : carte graphique à fond, processeur qui freine la carte graphique, mémoire pleine, mémoire vidéo pleine, carte trop chaude.
- **REC** : enregistre la session dans un fichier CSV (une ligne par seconde) et en donne un résumé.
- **OVERLAY** : petite fenêtre transparente toujours au premier plan. On la déplace à la souris, double-clic pour la fermer.
- **ÉPINGLER** : garde la fenêtre principale au premier plan.
- **THÈME** : Cyber, Toxic, Rage, Ocean, Sunset, Gold.
- **VUE** : Classique, Compact (jauges et courbes), Cockpit (jauges à droite, courbes et processus à gauche).
- La fenêtre se déplace en glissant la barre du haut et se redimensionne par les bords.
- Mesures **2 fois par seconde**. La carte graphique et le classement des processus sont lus dans des tâches séparées pour ne jamais ralentir l'affichage.

Tes réglages (thème, vue, épinglage, positions) sont retenus d'une fois sur l'autre.

## Utilisation

### Avec le programme

Télécharge `GamePulse.exe` dans la page [Releases](https://github.com/korroaera/game-pulse/releases) et double-clique dessus. Windows peut afficher un avertissement, car le programme n'est pas signé : c'est normal pour un petit projet libre. Tu peux vérifier le fichier avec le SHA-256 indiqué dans la release.

### Depuis le code

Il faut [Rust](https://rustup.rs) et les outils de compilation C++ de Visual Studio (Build Tools).

```
cargo run --release
cargo test
cargo build --release
```

Le programme se trouve ensuite dans `target\release\game-pulse.exe`.

Pour vérifier rapidement que tout démarre : `game-pulse.exe --selftest rapport.txt` ouvre la fenêtre 4 secondes, puis écrit « OK » dans le fichier si les mesures arrivent.

## Enregistrements

Les sessions sont écrites dans `Documents\GamePulse\session_AAAAMMJJ_HHMMSS.csv`. Colonnes : heure, charge du processeur et de la mémoire, charge, température, mémoire vidéo, puissance, fréquence et ventilateur de la carte graphique, débit du disque et du réseau. Le séparateur est la virgule et les décimales sont des points.

## Vie privée

Tout reste sur ton PC. Le programme n'envoie rien sur internet et ne demande aucun compte. Les réglages sont dans `%APPDATA%\GamePulse\settings.json`.

## Limites connues

- **Carte graphique** : seules les cartes **NVIDIA** sont mesurées (via NVML, installé avec les pilotes). Sans carte NVIDIA, les mesures du processeur et de la mémoire marchent, mais pas celles de la carte graphique.
- **Température du processeur** : Windows ne la donne pas simplement. Elle n'est pas affichée.
- **FPS** : non disponibles dans cette version.
- **Disque** : le débit est estimé en additionnant les lectures et écritures des processus. Il peut différer légèrement de celui du Gestionnaire des tâches.
- **Overlay** : il s'affiche au-dessus des jeux en fenêtre ou en plein écran fenêtré. Il ne s'affiche pas au-dessus du plein écran « exclusif ».
- **Mémoire** : le programme utilise environ 100 Mo, car le dessin passe par le pilote graphique (OpenGL).
- Testé uniquement sur Windows 10.

## Idées pour la suite

Température du processeur, FPS, cartes AMD et Intel, graphique de la session enregistrée, installateur, thèmes personnalisables.

## Construit avec

[egui / eframe](https://github.com/emilk/egui) pour l'interface, [sysinfo](https://github.com/GuillaumeGomez/sysinfo) pour le processeur, la mémoire, le réseau et les processus, [nvml-wrapper](https://github.com/rust-nvml/nvml-wrapper) pour la carte NVIDIA.

## Licence

MIT, voir `LICENSE`. Le projet est libre : forke-le et améliore-le.
