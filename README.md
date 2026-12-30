> **Archive.** Cette version Python de Game Pulse a ete remplacee par la version **Rust** (branche `main`), plus legere, plus rapide et plus complete. Elle reste ici pour memoire et peut etre reprise librement (licence MIT).
>
> Lancement : `pip install PySide6 psutil` puis `python run.py`.

# Game Pulse

Moniteur de performances pour joueurs sur Windows, avec un look « gamer » : jauges néon animées, courbes lumineuses, thèmes de couleurs et petit affichage qui reste au-dessus du jeu.

Il répond à la question : **« qu'est-ce qui fait ramer mon jeu ? »**

## Ce qu'il fait

- Charge du **processeur**, de la **mémoire**, de la **carte graphique** (charge, mémoire vidéo, température, puissance, fréquence, ventilateur).
- Courbes des 2 dernières minutes.
- Les **programmes les plus gourmands** en processeur.
- Un **diagnostic** en français (par exemple « le processeur freine la carte graphique »).
- **REC** : enregistre une session de jeu dans un fichier CSV et en donne un résumé.
- **OVERLAY** : petite fenêtre transparente toujours au premier plan. On la déplace à la souris, double-clic pour la fermer.
- **6 thèmes** de couleurs : Cyber, Toxic, Rage, Ocean, Sunset, Gold (bouton THÈME).
- **3 façades** : Classique, Compact (jauges et courbes), Cockpit (jauges à droite, courbes et processus à gauche) (bouton VUE).
- **ÉPINGLER** : garde la fenêtre au premier plan.
- Mesures **2 fois par seconde**. La carte graphique et les processus sont lus à part, pour ne pas ralentir l'affichage.

## Utilisation

### Avec le programme (.exe)

Télécharge `GamePulse.exe` dans la page [Releases](https://github.com/korroaera/game-pulse/releases) et double-clique dessus. Windows peut afficher un avertissement car le programme n'est pas signé : c'est normal pour un petit projet libre. Tu peux vérifier le fichier avec le SHA-256 indiqué dans la release.

### Depuis le code

Il faut Python 3.10 ou plus récent.

```
pip install PySide6 psutil
python run.py
```

Tu peux aussi double-cliquer sur `lancer.bat`.

### Tests

Double-clique sur `lancer_tests.bat`, ou : `python -m unittest discover -s tests -v`

### Fabriquer le .exe

Double-clique sur `build.bat`. Le résultat est dans `dist\GamePulse.exe`.

## Enregistrements

Les sessions sont écrites dans `Documents\GamePulse\session_AAAAMMJJ_HHMMSS.csv`, avec une ligne par seconde : charge du processeur et de la mémoire, charge, température, mémoire vidéo, puissance, fréquence et ventilateur de la carte graphique, débit du disque et du réseau. Le séparateur est la virgule et les décimales sont des points.

## Vie privée

Tout reste sur ton PC. Le programme n'envoie rien sur internet et ne demande aucun compte. Les réglages sont dans `%APPDATA%\GamePulse\settings.json`.

## Limites connues

- **Carte graphique** : seules les cartes **NVIDIA** sont mesurées (via `nvidia-smi`, installé avec les pilotes). Sans carte NVIDIA, les mesures du processeur et de la mémoire marchent, mais pas celles de la carte graphique.
- **Température du processeur** : Windows ne la donne pas simplement. Elle n'est pas affichée.
- **FPS** : non disponibles dans cette version.
- **Overlay** : il s'affiche au-dessus des jeux en fenêtre ou en plein écran fenêtré. Il ne s'affiche pas au-dessus du plein écran « exclusif ».
- Le look n'a été testé que sur Windows 10.

## Idées pour la suite

Température du processeur, FPS, cartes AMD et Intel, plus de thèmes, graphique de la session enregistrée, installateur.

## Licence

MIT, voir `LICENSE`. Le projet est libre : forke-le et améliore-le.
