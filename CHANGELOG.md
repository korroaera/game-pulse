# Historique des versions

## v1.0.0

Première version, écrite en Rust.

- Cinq jauges circulaires animées : processeur, carte graphique, mémoire, mémoire vidéo, température de la carte graphique.
- Courbes en direct des deux dernières minutes (CPU, GPU, RAM).
- Classement des programmes qui consomment le plus de processeur.
- Indicateurs : puissance, fréquence et ventilateur de la carte graphique, fréquence du processeur, disque, réseau.
- Diagnostic en français de ce qui limite les performances.
- Enregistrement des sessions en CSV (une ligne par seconde) avec un résumé à la fin.
- Overlay transparent qui reste au-dessus du jeu.
- Bouton ÉPINGLER pour garder la fenêtre au premier plan.
- Six thèmes de couleurs : Cyber, Toxic, Rage, Ocean, Sunset, Gold.
- Trois façades : Classique, Compact, Cockpit.
- Fenêtre sans bordure Windows, avec coins arrondis, déplaçable et redimensionnable.
- Réglages sauvegardés.
- Mesures 2 fois par seconde. La carte graphique (NVML) et les processus sont lus dans des tâches séparées.
- Consommation au repos inférieure à 1 % du processeur. Exécutable d'environ 5 Mo.
- 51 tests automatiques.
