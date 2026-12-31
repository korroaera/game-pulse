# Game Pulse

## [⬇ Télécharger Game Pulse pour Windows](https://github.com/korroaera/game-pulse/releases/latest/download/GamePulse-Setup.exe)

Clique sur le lien ci-dessus : le fichier **GamePulse-Setup.exe** se télécharge. Ouvre-le (double-clic) et suis les étapes. C'est tout.

Ce même fichier est aussi dans la liste des fichiers du dépôt, juste en dessous : [**GamePulse-Setup.exe**](https://github.com/korroaera/game-pulse/raw/main/GamePulse-Setup.exe) (télécharge directement la version du dépôt).

Moniteur de performances pour joueurs sur **Windows**, au look « gamer » : jauges néon animées, courbes lumineuses, graphique réseau, **18 thèmes**, **9 vues**, **5 tailles de fenêtre**, un petit affichage qui reste au-dessus du jeu et un enregistrement des sessions.

Il répond à la question : **« qu'est-ce qui fait ramer mon jeu ? »**

Écrit en **Rust** : un seul fichier `GamePulse.exe` d'environ 5 Mo, sans installation et sans compte.

## Sommaire

1. [Installation et lancement](#installation-et-lancement)
2. [Ce que le programme affiche](#ce-que-le-programme-affiche)
3. [Les boutons de la barre du haut](#les-boutons-de-la-barre-du-haut)
4. [Raccourcis clavier](#raccourcis-clavier)
5. [Les 18 thèmes](#les-18-thèmes)
6. [Les 9 vues](#les-9-vues)
7. [Taille de la fenêtre et fluidité](#taille-de-la-fenêtre-et-fluidité)
8. [Réseau](#réseau)
9. [Enregistrer une session (REC)](#enregistrer-une-session-rec)
10. [Ventilateur de la carte graphique](#ventilateur-de-la-carte-graphique)
11. [Température du processeur](#température-du-processeur)
12. [Overlay](#overlay)
13. [Réglages sauvegardés](#réglages-sauvegardés)
14. [Vie privée](#vie-privée)
15. [Limites connues](#limites-connues)
16. [Compiler le programme soi-même](#compiler-le-programme-soi-même)
17. [Organisation du code](#organisation-du-code)
18. [Historique et licence](#historique-et-licence)

## Installation et lancement

### Avec l'installateur (recommandé)

1. Clique sur [**GamePulse-Setup.exe**](https://github.com/korroaera/game-pulse/releases/latest/download/GamePulse-Setup.exe) (c'est toujours la dernière version).
2. Ouvre le fichier téléchargé (double-clic) et suis les étapes. Il n'a pas besoin des droits administrateur : le programme est installé dans ton dossier d'utilisateur.
3. Tu peux choisir un raccourci sur le Bureau et le lancement au démarrage de Windows.

Pour désinstaller : « Applications et fonctionnalités » de Windows. Le désinstallateur propose de supprimer aussi tes réglages ; il ne touche jamais à tes enregistrements CSV. Pour mettre à jour, relance simplement le nouvel installateur : il garde tes réglages.

### Sans installer (version portable)

Sur la page [Releases](https://github.com/korroaera/game-pulse/releases/latest), télécharge **GamePulse-Portable.exe** et double-clique dessus. Rien à installer.

Si tu lances Game Pulse alors qu'il est déjà ouvert (par exemple en double-cliquant plusieurs fois), il n'ouvre pas une deuxième fenêtre : il ramène la première au premier plan.
Windows peut afficher un avertissement (« Windows a protégé votre ordinateur ») car le programme n'est pas signé numériquement. C'est normal pour un petit projet libre : clique sur « Informations complémentaires » puis « Exécuter quand même ». Pour vérifier que le fichier n'a pas été modifié, compare son empreinte avec le SHA-256 indiqué dans la release :

```
certutil -hashfile GamePulse-Setup.exe SHA256
```

### Ce qu'il faut sur le PC

- **Windows 10 (version 1709 ou plus récente) ou Windows 11**, 64 bits.
- Aucun composant à installer : le programme embarque ce dont il a besoin.
- Une carte graphique avec un pilote à jour, compatible **OpenGL 2 ou plus** (toutes les cartes récentes). Sans accélération graphique (machine virtuelle sans carte), une fenêtre explique le problème au démarrage.

**Cartes graphiques gérées**

| Carte | Ce qui est mesuré |
|---|---|
| **NVIDIA** | Charge, mémoire vidéo, température, puissance, fréquence, ventilateur, et contrôle du ventilateur. |
| **AMD, Intel et autres** | Charge et mémoire vidéo (compteurs de performance de Windows), puis **température, fréquence du cœur, vitesse du ventilateur et puissance** (en % de la puissance maximale de la carte, écrit « 21 % TDP ») par l'interface de Windows que le Gestionnaire des tâches utilise. Chaque mesure n'apparaît que si le **pilote** de la carte la fournit ; sinon elle reste « N/A ». Le **contrôle du ventilateur** est réservé aux cartes NVIDIA (voir plus bas). |
| **Aucune détectée** | Le processeur, la mémoire, le réseau, le disque et les processus fonctionnent quand même. |

Le processeur, la mémoire, le réseau, le disque et les processus fonctionnent avec n'importe quel matériel.

### Mises à jour

- **Rythme** : une mise à jour est prévue **toutes les 2 semaines, le dimanche à 16 h**.
- **Si le numéro de version est le même que la fois d'avant, c'est qu'aucun problème n'a été détecté.**
- **Un problème ?** N'hésite pas à le signaler dans l'onglet [Issues](https://github.com/korroaera/game-pulse/issues) du dépôt (décris ce que tu as vu, ta carte graphique et ta version de Windows). En cas d'urgence, le problème sera corrigé **dans la journée**.
- **Être prévenu d'une nouvelle version** : sur la page du dépôt, clique sur **Watch → Custom → Releases** : GitHub t'envoie une notification à chaque nouvelle version.
- **Mettre à jour (depuis la 1.3.0)** : Game Pulse prévient tout seul. Quand une version plus récente existe, un bouton **MISE À JOUR x.y.z** apparaît dans la barre du bas (ou touche **U**). Un clic : le programme télécharge l'installateur, **vérifie son empreinte SHA-256**, se ferme, installe la nouvelle version en silencieux (tes réglages sont conservés) et se rouvre. Dans le menu (bouton à trois traits), **VÉRIFIER LES MISES À JOUR** cherche tout de suite, et **VÉRIF. AUTO** active ou coupe la recherche automatique.
- **Version portable** : elle te prévient aussi, mais le bouton ouvre la page de téléchargement au lieu d'installer (elle ne s'installe pas toute seule).
- **Avec une version plus ancienne que la 1.3.0** : elle ne sait pas se mettre à jour. Télécharge une fois le nouvel installateur et lance-le par-dessus : les mises à jour suivantes se feront depuis le programme. Rien d'autre à installer : ni Python, ni Rust, ni aucune autre bibliothèque.

## Ce que le programme affiche

| Élément | Contenu |
|---|---|
| **5 jauges** | Processeur (CPU), carte graphique (GPU), mémoire vive (RAM), mémoire vidéo (**VRAM (GPU)** : la mémoire de la carte graphique), température de la carte graphique. Chaque jauge glisse en douceur vers sa valeur et change de couleur avec la charge. |
| **Dans chaque carte** | Le **nom du composant en haut à droite** (par exemple « i7-4790K », « GTX 1070 », « DDR3 1600 MHz » : la génération et la vitesse de la mémoire vive) et, en bas, une information utile : fréquence du processeur (et sa température), température de la carte graphique, mémoire utilisée sur la mémoire totale. Si la carte est trop étroite pour le nom, il est raccourci (« DDR3 ») ou masqué. |
| **Courbes des 2 dernières minutes** | CPU, GPU et RAM. Les courbes glissent en continu vers la gauche. |
| **Graphique réseau** | Débit reçu et envoyé de la carte réseau principale, comme le Gestionnaire des tâches (voir [Réseau](#réseau)). |
| **Top processus** | Les programmes qui consomment le plus de processeur, avec leur mémoire. Les processus du même nom sont regroupés (par exemple « chrome (12) »). |
| **8 indicateurs** | Puissance, fréquence et ventilateur de la carte graphique, fréquence du processeur, température du processeur (voir [Température du processeur](#température-du-processeur)), débit du disque, débit réseau reçu et envoyé. La fréquence du processeur est aussi écrite sous la jauge CPU. |
| **Diagnostic** | Une phrase en français qui explique ce qui limite les performances : carte graphique à fond, processeur qui freine la carte graphique, mémoire pleine, mémoire vidéo pleine, carte ou processeur trop chaud. |

Côté dessin : les cartes ont un léger dégradé, les jauges sont graduées comme un cadran et un petit point marque le bout de l'arc, et les cases d'indicateurs portent une barre de la couleur du thème.

Les mesures sont prises **4 fois par seconde**. La carte graphique et le classement des processus sont lus dans des tâches séparées, pour ne jamais ralentir l'affichage.

## Les boutons de la barre du haut

| Bouton | Ce qu'il fait |
|---|---|
| **THÈME** | Ouvre un panneau avec l'aperçu des 18 thèmes. Clique sur celui que tu veux. |
| **VUE** | Ouvre un panneau avec une vignette de chacune des 9 vues. |
| **TAILLE** | Ouvre un panneau pour choisir la taille de la fenêtre et la fluidité de l'affichage. |
| **ÉPINGLER** | Garde la fenêtre principale au premier plan, au-dessus des autres. |
| **OVERLAY** | Affiche ou cache le petit affichage transparent qui reste au-dessus du jeu. |
| **REC** | Démarre ou arrête l'enregistrement d'une session dans un fichier CSV. |
| **Trois traits** (à gauche du logo) | Ouvre le menu des pages : **Tableau de bord** (l'affichage habituel) et **Ventilateurs** (contrôle du ventilateur de la carte graphique, voir plus bas). Il contient aussi **Vérifier les mises à jour** et **Vérif. auto : oui/non** (voir [Mises à jour](#mises-à-jour)). |
| **—** et **✕** | Réduire et fermer. |
| **SESSIONS** (en bas) | Ouvre le dossier des enregistrements. |

Quand la fenêtre est étroite, les boutons passent automatiquement à la ligne suivante. Pour fermer un panneau : clique en dehors, appuie sur Échap ou clique à nouveau sur son bouton. Si le panneau est plus grand que la fenêtre, fais-le défiler avec la molette.

La fenêtre n'a pas de bordure Windows : fais-la glisser par la barre du haut et redimensionne-la par ses bords et ses coins.

## Raccourcis clavier

| Touche | Action |
|---|---|
| **T** | Ouvrir ou fermer le panneau des thèmes |
| **V** | Ouvrir ou fermer le panneau des vues |
| **S** | Ouvrir ou fermer le panneau taille et fluidité |
| **+** ou **=** | Fenêtre plus grande |
| **-** | Fenêtre plus petite |
| **P** | Épingler / désépingler |
| **O** | Afficher / cacher l'overlay |
| **R** | Démarrer / arrêter l'enregistrement |
| **U** | Mise à jour : installe la nouvelle version proposée, ou cherche s'il y en a une |
| **Échap** | Fermer le panneau ouvert |

## Les 18 thèmes

**Les 12 premiers** : Cyber (cyan et magenta, le thème par défaut), Toxic (vert acide), Rage (rouge et orange), Ocean (bleu et turquoise), Sunset (rose et orange), Gold (or), Matrix (vert sur noir), Ice (bleu glacé), Lava (orange magma), Aurora (vert et violet), Mono (gris et blanc) et **Snow**, un thème **clair**.

**Les 6 thèmes « deux couleurs opposées »** : chacun associe une couleur chaude et une couleur froide qui se répondent : les jauges, les courbes et les boutons les utilisent tous les deux.

| Thème | Les deux couleurs |
|---|---|
| **Fusion** | Orange et cyan, sur un fond bleu nuit |
| **Royal** | Violet et or, sur un fond indigo |
| **Candy** | Rose et vert d'eau, un thème **clair** |
| **Tropic** | Corail et turquoise, sur un fond vert sombre |
| **Cobalt** | Bleu électrique et ambre, sur un fond bleu marine |
| **Joker** | Vert citron et magenta, sur un fond prune |

Le texte et les courbes de chaque thème sont vérifiés par des tests automatiques pour rester lisibles (contraste d'au moins 4,5 contre 1, la norme d'accessibilité WCAG).

## Les 9 vues

Les vues rangent les mêmes cartes autrement. Chacune s'adapte à la taille de la fenêtre : les cartes sont calculées à partir de la place disponible, et la fenêtre ne peut pas être réduite en dessous du minimum de la vue.

| Vue | Description |
|---|---|
| **Classique** | 5 jauges, puis courbes, réseau et processus, puis les 8 indicateurs. |
| **Compact** | Jauges, courbes et réseau, sans le reste. Fenêtre plus basse. |
| **Cockpit** | Jauges en grille à droite ; courbes, réseau et processus à gauche ; indicateurs en bas. |
| **Bandeau** | Seulement les 5 jauges, dans une fenêtre large et basse. Pratique pour un coin d'écran. |
| **Colonne** | Fenêtre haute et étroite : jauges sur 2 rangées, courbes, réseau, processus. Les indicateurs apparaissent si la fenêtre est assez haute. |
| **Courbes** | Jauges en haut, puis deux grands graphiques côte à côte (performances et réseau), puis les indicateurs. |
| **Jauges XL** | De grandes jauges et les indicateurs. |
| **Réseau** | Un grand graphique réseau avec les indicateurs à côté, et les jauges dessous. |
| **Tableau** | Courbes en haut, jauges au milieu, puis processus, réseau et indicateurs en bas. |

## Taille de la fenêtre et fluidité

Le bouton **TAILLE** (ou les touches **+** et **-**) agrandit ou réduit **toute l'interface et la fenêtre ensemble**, donc chaque vue et chaque thème restent bien proportionnés :

| Taille | Zoom |
|---|---|
| Petit | 85 % |
| Normal | 100 % |
| Grand | 120 % |
| Très grand | 140 % |
| Géant | 165 % |

La taille est limitée automatiquement pour que la fenêtre ne dépasse jamais ton écran.

Le même panneau règle la **fluidité** (nombre d'images dessinées par seconde) :

| Mode | Images par seconde | Pour qui |
|---|---|---|
| Éco | 20 | Économiser le processeur |
| Fluide | 30 | Recommandé (par défaut) |
| Max | 60 | Mouvements les plus doux |

Quand rien ne bouge, le programme se redessine moins souvent pour consommer très peu.

## Réseau

Le graphique réseau reprend le principe de l'onglet Ethernet du Gestionnaire des tâches :

- Il montre le débit **reçu** et **envoyé** de la **carte réseau principale**, détectée automatiquement : la plus utilisée depuis le démarrage, en ignorant les cartes virtuelles (boucle locale, VPN, machines virtuelles, WSL...). Son nom (par exemple « Ethernet ») s'affiche en haut à droite du graphique.
- Les débits sont en **bits par seconde** (Kbit/s, Mbit/s, Gbit/s), comme dans le Gestionnaire des tâches.
- L'**échelle verticale s'adapte** au trafic (minimum 100 Kbit/s) : elle monte tout de suite pendant un téléchargement et redescend doucement ensuite.

## Enregistrer une session (REC)

Le bouton **REC** écrit une ligne par seconde dans `Documents\GamePulse\session_AAAAMMJJ_HHMMSS.csv`. À l'arrêt, un résumé s'affiche en bas (durée, charge moyenne du processeur et de la carte graphique, température maximale).

Colonnes du fichier : `heure`, `cpu_pct`, `ram_pct`, `gpu_pct`, `gpu_temp_c`, `vram_mo`, `gpu_watts`, `gpu_mhz`, `ventilo_pct`, `disque_lecture_mo_s`, `disque_ecriture_mo_s`, `reseau_recu_ko_s`, `reseau_envoye_ko_s`, `cpu_temp_c` (vide sauf si un outil de capteurs donne la vraie température du processeur, voir plus bas). Le séparateur est la virgule et les décimales sont des points, donc le fichier s'ouvre dans Excel, LibreOffice ou n'importe quel outil de données.

## Ventilateur de la carte graphique

La page **Ventilateurs** du menu (bouton à trois traits) permet de régler la vitesse du ventilateur de la **carte graphique NVIDIA** (pas ceux de la carte mère ni des autres composants).

- Windows impose les **droits administrateur** pour ce réglage : un bouton **Relancer en administrateur** apparaît, Windows te demande de confirmer.
- Règle la vitesse avec le curseur, puis clique sur **APPLIQUER**. **AUTOMATIQUE** rend le contrôle à la carte.
- La zone **rouge** du curseur est interdite à la température du moment.

**Protections (impossibles à contourner)**
- Vitesse trop basse pour la température : refusée, le ventilateur repasse tout de suite en automatique et un message **SURCHAUFFE** s'affiche.
- La carte chauffe pendant un réglage manuel : retour immédiat en automatique.
- À partir de **85 °C** : réglage manuel bloqué, jusqu'à ce que la carte soit redescendue sous 80 °C.
- Game Pulse se ferme ou plante : le ventilateur repasse en automatique. Un petit processus de garde fait la même chose si le programme est tué.
- Si le pilote refuse le retour en automatique, le ventilateur est mis à 100 %.

| Température de la carte | Vitesse minimale |
|---|---|
| moins de 50 °C | aucune |
| 50 à 59 °C | 25 % |
| 60 à 69 °C | 40 % |
| 70 à 74 °C | 55 % |
| 75 à 79 °C | 70 % |
| 80 à 84 °C | 85 % |
| 85 °C et plus | 100 % (manuel bloqué) |

Selon la carte et le pilote, le réglage peut être refusé : Game Pulse l'indique alors par un message.

Avec une carte **AMD ou Intel**, la page n'a pas de curseur : elle affiche la température et la vitesse du ventilateur si le pilote les donne, et explique qu'il faut utiliser le logiciel du fabricant (AMD Software Adrenalin, Intel Arc Control) pour le régler.

## Température du processeur

Windows ne donne pas la température des cœurs du processeur sans un pilote spécial, qui demande les droits administrateur. Game Pulse n'installe aucun pilote. Il utilise deux sources, dans cet ordre :

| Source | Ce que tu vois | Précision |
|---|---|---|
| **Un outil de capteurs déjà lancé** : LibreHardwareMonitor ou OpenHardwareMonitor | `45 °C`, case **TEMP CPU** | La vraie température du processeur (« CPU Package » chez Intel, « Tctl/Tdie » chez AMD). |
| **La température générale du PC, donnée par Windows** (rien à installer ; son nom technique est « zone thermique ACPI ») | `~30 °C`, case **TEMP PC** (sous la jauge CPU : « PC ~30 °C ») | **Approximative** : c'est la température d'une zone de la carte mère ou du boîtier, pas des cœurs du processeur. Sur beaucoup de PC de bureau, elle ne bouge presque pas. |

Le signe **~** et le mot **PC** rappellent que cette valeur n'est pas celle du processeur.

**Pour avoir la vraie température**
1. Télécharge [LibreHardwareMonitor](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor) (libre et gratuit) et lance-le **en administrateur** (il en a besoin pour lire le processeur).
2. Dans son menu **Options**, ouvre **Remote Web Server** et clique sur **Run** (port 8085, le réglage par défaut).
3. Laisse-le ouvert. Game Pulse le repère tout seul (au bout de 10 secondes au plus) et passe en **TEMP CPU**. Si tu fermes l'outil, Game Pulse revient à la valeur « TEMP PC ».

Où la température apparaît : sous la jauge CPU (à côté de la fréquence), dans la case de la température, dans l'overlay, et dans le fichier CSV (seulement pour la vraie température). Avec un outil de capteurs, le diagnostic prévient à partir de **90 °C**.

Game Pulse ne se connecte qu'à `127.0.0.1` (ton propre PC) pour parler à l'outil de capteurs : rien ne sort de l'ordinateur.

## Overlay

Un petit affichage transparent qui reste au-dessus de tout : CPU (charge et température), GPU (charge et température), RAM, mémoire vidéo (**VRAM (GPU)**, celle de la carte graphique) et débit réseau reçu. **Glisse-le** pour le déplacer et **double-clique** dessus pour le fermer. Sa position est retenue.

Il s'affiche au-dessus des jeux en **fenêtré** et en **plein écran fenêtré** (« sans bordure »). Il ne peut pas s'afficher au-dessus du plein écran « exclusif » : c'est une limite de Windows.

## Réglages sauvegardés

Le programme retient dans `%APPDATA%\GamePulse\settings.json` : le thème, la vue, la taille, la fluidité, l'épinglage, l'overlay, la position des fenêtres et le choix de la vérification automatique des mises à jour. Un fichier absent ou abîmé est remplacé par les valeurs par défaut ; le fichier d'une ancienne version est lu sans problème.

## Vie privée

Tes mesures, tes enregistrements et tes réglages restent sur ton PC : le programme ne demande **aucun compte** et n'envoie **aucune donnée** vous concernant. Les enregistrements sont dans `Documents\GamePulse` et les réglages dans `%APPDATA%\GamePulse`.

**Une seule connexion internet : la vérification des mises à jour** (depuis la version 1.3.0). Au démarrage, puis toutes les 12 heures, le programme demande à GitHub (`api.github.com`) quelle est la dernière version. GitHub voit alors, comme pour n'importe quel site, l'adresse IP de ton PC et le nom « GamePulse/numéro de version » ; rien d'autre n'est envoyé. Tu peux désactiver cette vérification dans le menu (bouton à trois traits) : **VÉRIF. AUTO : NON**. Rien n'est jamais téléchargé ni installé sans ton clic sur le bouton « MISE À JOUR ».

## Limites connues

- **Carte graphique** : NVIDIA complète (via NVML, installé avec les pilotes). Pour AMD, Intel et les autres, la charge et la mémoire vidéo viennent des compteurs de Windows, et la température, la fréquence, le ventilateur et la puissance de l'interface de Windows (D3DKMT) : **seulement si le pilote les fournit**. Cette interface est vérifiée sur une carte NVIDIA (mêmes valeurs que `nvidia-smi`), mais je n'ai **aucune carte AMD ni Intel** pour l'essayer : sur ces cartes, il est possible que certaines mesures restent « N/A ». Le **réglage du ventilateur** n'existe que pour NVIDIA : pour AMD ou Intel il faudrait utiliser les bibliothèques du fabricant, et je n'écris pas dans une carte que je ne peux pas tester.
- **Température du processeur** : la vraie valeur demande LibreHardwareMonitor ou OpenHardwareMonitor lancé en administrateur (voir [Température du processeur](#température-du-processeur)). Sans eux, seule la zone ACPI de Windows est affichée, qui est approximative. La lecture de ces outils est testée avec des données types et un faux serveur local, pas avec le vrai logiciel.
- **Mémoire vive** : la génération (DDR, DDR2, DDR3, DDR4, DDR5) et la vitesse viennent de la description du PC (SMBIOS), lue sans droits administrateur. Certains PC (machines virtuelles, ordinateurs portables) ne la donnent pas : le nom de la mémoire est alors masqué. La vitesse affichée est celle utilisée, qui peut être plus basse que celle écrite sur les barrettes.
- **Mises à jour** : l'installateur n'est pas signé numériquement (Windows peut afficher un avertissement) ; le programme contrôle son empreinte SHA-256 avant de le lancer, mais cela protège d'un fichier abîmé, pas d'un compte GitHub piraté. La recherche et le téléchargement sont testés sur le vrai GitHub, et l'installation en silencieux avec réouverture est testée sur le PC de test (Windows 10) ; je n'ai pas pu l'essayer sur Windows 11 ni derrière un proxy d'entreprise.
- **FPS** : non disponibles dans cette version.
- **Disque** : le débit est estimé en additionnant les lectures et écritures des processus. Il peut différer légèrement du Gestionnaire des tâches.
- **Réseau** : un seul adaptateur est affiché (le principal).
- **Overlay** : pas au-dessus du plein écran exclusif (voir plus haut).
- **Mémoire** : le programme utilise environ 100 Mo, car le dessin passe par le pilote graphique (OpenGL).
- **Consommation** : mesurée sur le PC de test (processeur à 8 coeurs logiques, taille Normale) : environ **1,5 %** du processeur en mode Éco, **1,9 %** en mode Fluide, **2,6 %** en mode Max, et environ 1 point de plus avec l'overlay ouvert. Ces valeurs dépendent du PC et de ce qu'il fait par ailleurs.
- Développé et essayé sur Windows 10 avec une carte GTX 1070 uniquement.

## Compiler le programme soi-même

Il faut [Rust](https://rustup.rs) et les outils de compilation C++ de Visual Studio (Build Tools, avec le SDK Windows pour l'icône).

```
cargo run --release       # lancer
cargo build --release     # fabriquer target\release\game-pulse.exe
cargo test         # lancer les tests automatiques
```

Le programme fabriqué se trouve dans `target\release\game-pulse.exe`. Si le compilateur de ressources Windows est absent, l'exécutable est fabriqué sans son icône.

Pour vérifier rapidement qu'une version démarre : `game-pulse.exe --selftest rapport.txt` ouvre la fenêtre 4 secondes, puis écrit « OK » dans le fichier si les mesures arrivent. L'option `--theme fusion` (ou tout autre nom de thème) force un thème au lancement, pratique pour les captures.

L'icône se redessine avec `powershell -ExecutionPolicy Bypass -File assets\make_icon.ps1`.

## Organisation du code

| Fichier | Rôle |
|---|---|
| `src/sensors.rs` | Mesures : processeur, mémoire, réseau, processus, carte NVIDIA (NVML), diagnostic. |
| `src/cpu_temp.rs` | Température du processeur : outil de capteurs sur ce PC, sinon zones ACPI de Windows. |
| `src/hardware.rs` | Nom du processeur, génération et vitesse de la mémoire vive (SMBIOS), fréquence réelle du processeur. |
| `src/gpu_generic.rs` | Carte graphique AMD, Intel et autres : charge et mémoire par les compteurs Windows. |
| `src/gpu_perf.rs` | Température, fréquences, ventilateur et puissance de n'importe quelle carte, par l'interface de Windows (D3DKMT). |
| `src/sampler.rs` | Tâches de mesure en arrière-plan (rapide, carte graphique, processus). |
| `src/history.rs` | Historique horodaté des courbes et enregistrement CSV. |
| `src/display.rs` | Tailles de fenêtre, fluidité, lissage des jauges, échelle du réseau. |
| `src/layouts.rs` | Les 9 vues, le découpage adaptatif, la barre de titre qui passe à la ligne, les panneaux de choix. |
| `src/theme.rs` | Les 18 thèmes et le calcul des couleurs. |
| `src/widgets.rs` | Dessin : jauges, courbes, processus, boutons, vignettes et aperçus. |
| `src/app.rs` | La fenêtre : barre de titre, panneaux, raccourcis, overlay. |
| `src/settings.rs` | Lecture et écriture des réglages. |

Le projet compte plus de 130 tests automatiques (`cargo test`) : mesures, historique, CSV, réglages, contraste des thèmes, et placement de **chaque vue à plusieurs tailles de fenêtre** (aucune carte ne sort de la zone ni ne chevauche une autre).

## Historique et licence

Game Pulse est en **version 1.0**. Les versions d'avant ont été renumérotées en 0.x (voir le début de [CHANGELOG.md](CHANGELOG.md)). Voir [CHANGELOG.md](CHANGELOG.md) pour le détail. Une première version écrite en Python est archivée dans la branche [`python-legacy`](https://github.com/korroaera/game-pulse/tree/python-legacy).

Licence **MIT** (voir `LICENSE`) : le projet est libre, tu peux le forker et l'améliorer.

Construit avec [egui / eframe](https://github.com/emilk/egui) (interface), [sysinfo](https://github.com/GuillaumeGomez/sysinfo) (processeur, mémoire, réseau, processus) et [nvml-wrapper](https://github.com/rust-nvml/nvml-wrapper) (carte NVIDIA).
