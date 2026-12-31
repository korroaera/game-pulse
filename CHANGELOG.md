# Historique des versions

**Numérotation** : la **v1.0.0** est la première version « finale ». Les versions d'avant ont été renumérotées en 0.x ainsi :

| Ancien numéro | Numéro actuel |
|---|---|
| 1.0.0 | 0.1.0 |
| 1.1.0 à 1.1.5 | 0.2.0 à 0.2.5 |
| 1.2.0, 1.2.1 | 0.3.0, 0.3.1 |
| 1.3.0 à 1.3.2 | 0.4.0 à 0.4.2 |
| 1.4.0 | 0.5.0 |
| 2.0.0 | 0.6.0 |

Les programmes téléchargeables des anciennes versions affichent encore leur ancien numéro dans leurs propriétés (le fichier n'a pas été refabriqué).

## v1.3.1

**Correction : liseré blanc et boutons Windows qui apparaissaient autour des fenêtres**
- Quand on cliquait sur l'overlay ou sur la fenêtre, ou qu'on cliquait ailleurs, des éléments blancs pouvaient apparaître sur les bords, avec la croix et le « – » de Windows en haut à droite, comme sur une fenêtre ordinaire. Ces fenêtres sans bordure gardent en réalité un cadre Windows invisible, que Windows repeignait à chaque changement de focus. Le programme interdit maintenant ce repeint (messages `WM_NCPAINT` et `WM_NCACTIVATE`), pour l'overlay et pour la fenêtre principale.

**Vérifié** : sur le PC de test, avec l'overlay et la fenêtre principale réduite (comme en jeu), 50 changements de focus de suite avec une capture d'écran à 20, 40, 80, 150 et 250 ms après chacun. Version 1.3.0 : du blanc apparaît hors de l'overlay dans **27 changements sur 50**. Version 1.3.1 : **0 sur 50**. Le glisser de l'overlay, le changement de taille (touches + et -), les raccourcis clavier et la position de l'overlay fonctionnent comme avant.
**Non vérifié** : je n'ai pas vu moi-même la croix et le « – » en haut à droite (seulement les pixels blancs) ; ils viennent très probablement du même cadre. Le test de la fenêtre principale ne peut pas compter les pixels blancs à l'intérieur (ses graphiques bougent en permanence) : seule la zone autour de la fenêtre est mesurée (252 pixels blancs avec la 1.3.0, 0 avec la 1.3.1).

## v1.3.0

**Nouveau : Game Pulse prévient quand une nouvelle version existe, et se met à jour en un clic**
- Au démarrage (puis toutes les 12 heures), le programme demande à GitHub quelle est la dernière version. S'il y en a une plus récente, un bouton **MISE À JOUR x.y.z** apparaît dans la barre du bas. Un clic (ou la touche **U**) : téléchargement de l'installateur, **vérification de son empreinte SHA-256** (et de sa taille), fermeture du programme, installation en silencieux (réglages conservés) et réouverture. Pendant le téléchargement, le bouton affiche le pourcentage.
- Rien n'est téléchargé ni installé sans ce clic. Si l'empreinte attendue est introuvable ou différente, l'installation automatique est refusée.
- La **version portable** prévient aussi, mais le bouton ouvre la page de téléchargement.
- Dans le menu (bouton à trois traits) : **Vérifier les mises à jour** (recherche immédiate, avec une réponse même quand on est à jour) et **Vérif. auto : oui/non** (réglage mémorisé). C'est la seule connexion internet du programme ; elle n'envoie que ce que n'importe quel site voit (adresse IP, nom « GamePulse/numéro de version »).
- Pas de nouvelle bibliothèque : tout passe par WinHTTP et le composant de chiffrement de Windows. L'installateur accepte un paramètre `/RELAUNCH=1` qui rouvre le programme après une installation silencieuse.
- Options de contrôle cachées : `--fake-version <numéro>` (fait comme si le programme avait ce numéro), `--update-dry-run` (télécharge et vérifie sans installer), `--multi` (autorise une deuxième fenêtre).

**Important** : seules les versions **1.3.0 et suivantes** savent se mettre à jour. Avec une version plus ancienne, il faut télécharger une fois le nouvel installateur et le lancer par-dessus ; les mises à jour suivantes se feront depuis le programme.

**Vérifié** : lecture de la dernière version, téléchargement (4,2 Mo) et contrôle de l'empreinte sur le vrai GitHub ; bouton « MISE À JOUR » et lignes du menu affichés (lus à l'écran) ; téléchargement avec pourcentage dans le programme (mode test) ; 157 tests automatiques réussis (versions, lecture de la réponse GitHub, empreinte SHA-256 de Windows, ligne de commande de l'installateur, étapes de la mise à jour). L'installation en silencieux a été essayée dans un dossier d'essai séparé (autre identifiant, autre dossier, aucun raccourci), avec une instance de Game Pulse ouverte : elle est fermée automatiquement, la nouvelle version s'installe et Game Pulse se rouvre, en 5 secondes environ.
**Non vérifié** : le tout premier vrai cycle (clic sur le bouton dans une 1.3.0 installée, vers une version publiée plus tard) ne pourra être vu qu'avec la prochaine version, car il n'en existe pas encore de plus récente ; Windows 11 ; un proxy d'entreprise ; une coupure de connexion en plein téléchargement sur le vrai réseau (les cas d'échec sont couverts par des tests, pas essayés en vrai) ; l'installateur n'est pas signé numériquement.

## v1.2.0

**Nouveau : le modèle de la carte AMD et Intel s'affiche**
- Sur une jauge un peu étroite, le nom de la carte était réduit à son premier mot : « AMD Radeon RX 6700 XT » devenait juste « AMD ». Le nom est maintenant raccourci en gardant le modèle, comme pour NVIDIA (« GTX 1070 ») : « RX 6700 XT », « RX 580 », « HD 5770 », « UHD Graphics 630 », « Arc A770 »… Un processeur graphique intégré AMD dont le pilote ne donne pas de modèle s'affiche « Radeon Graphics ».
- Si même le nom raccourci ne tient pas, un premier mot de 2 lettres (« RX ») n'est plus affiché seul : mieux vaut rien qu'un mot qui ne veut rien dire.

**Correction : l'overlay disparaissait quand on changeait la taille**
- Quand on changeait la taille de l'interface (touches + et -, ou le choix « Taille »), la petite fenêtre de l'overlay était déplacée par erreur : sa position était divisée par le zoom, et elle partait souvent hors de l'écran (il fallait la fermer et la rouvrir). Elle garde maintenant sa place à toutes les tailles : seule sa taille change.
- Sa position n'est plus enregistrée pendant que le zoom change, pour ne pas mémoriser une position fausse.

**Vérifié** : sur le PC de test (écran 2560 × 1440), l'overlay reste exactement au même endroit en passant par les 4 tailles (zoom 0,85 / 1 / 1,2 / 1,4), à la hausse comme à la baisse, et il n'est jamais caché ni hors de l'écran (mesuré toutes les 0,1 s). Avant la correction, la même manipulation l'envoyait à x = 2833 sur un écran de 2560 de large. Les noms de cartes sont couverts par des tests (AMD, ATI, Intel, Arc, NVIDIA) et la place disponible est vérifiée dans toutes les vues.
**Non vérifié** : aucune carte AMD ou Intel réelle n'a pu être essayée (le nom raccourci est testé avec les noms que Windows donne habituellement à ces cartes). Un overlay déplacé tout près du bord droit de l'écran peut dépasser légèrement quand la taille grandit ; il suffit alors de le faire glisser.

## v1.1.0

(Cette version a été publiée un court instant sous le numéro 1.0.1, puis renumérotée 1.1.0.)

**Correction : cartes AMD, Intel et autres**
- Avec une carte qui n'est pas NVIDIA, la **fréquence**, la **température**, le **ventilateur** et la **puissance** restaient vides (« N/A »). Elles sont maintenant lues par l'interface de Windows que le Gestionnaire des tâches utilise (D3DKMT), pour toutes les marques : température et fréquence du cœur (jauge « TEMP GPU », case « FRÉQ. GPU », overlay), vitesse du ventilateur en %, et puissance en % de la puissance maximale de la carte (case « PUISSANCE GPU », écrite « 21 % TDP »). Chaque mesure n'apparaît que si le pilote de la carte la fournit.
- **Page Ventilateurs** : pour une carte non NVIDIA, elle affiche maintenant la température et la vitesse, et explique pourquoi il n'y a pas de curseur (le réglage reste réservé aux cartes NVIDIA : je n'écris pas dans une carte que je ne peux pas tester).

**Vérifié / non vérifié**
- Cette interface a été comparée à `nvidia-smi` sur la GTX 1070 : température 54 et 54, fréquence du cœur 987 et 987 MHz, ventilateur 27 % et 27 %, puissance 21 % de la limite (35 W sur 166 W). Les tailles exactes des structures attendues par Windows sont vérifiées à la compilation, et 5 nouveaux tests couvrent les conversions.
- **Non vérifié : aucune carte AMD ni Intel n'a pu être essayée.** Si leur pilote ne fournit pas une mesure, elle reste « N/A ». Le contrôle du ventilateur AMD/Intel n'existe pas.

## v1.0.0

**Nouveautés**
- **6 nouveaux thèmes « deux couleurs opposées »** (18 au total) : **Fusion** (orange et cyan), **Royal** (violet et or), **Candy** (rose et vert d'eau, un thème clair), **Tropic** (corail et turquoise), **Cobalt** (bleu électrique et ambre) et **Joker** (vert citron et magenta). Les deux couleurs d'un thème servent aux jauges, aux courbes et aux boutons. Chacun est vérifié par les mêmes tests de lisibilité que les autres (contraste d'au moins 4,5).
- **Finition du dessin** : léger dégradé sur les cartes (bord lisse), graduations dans les jauges comme un cadran, petit point au bout de l'arc de la jauge, et barre de la couleur du thème sur les cases d'indicateurs.
- **Case « FRÉQ. CPU » de retour** : elle avait été remplacée par la température du processeur dans la 0.9.0. Il y a maintenant **8 indicateurs** : la fréquence et la température du processeur ont chacune leur case.
- Option de lancement `--theme <nom>` pour forcer un thème (utile pour les contrôles).

**Vérifié / non vérifié**
- 137 tests automatiques réussis (dont un test qui dessine cartes, jauges, cases et aperçus avec chacun des 18 thèmes).
- Les 18 thèmes ont été lancés l'un après l'autre : le fond affiché est exactement celui du thème. Dans les 6 nouveaux thèmes, la lecture de l'écran par reconnaissance de texte retrouve les 13 repères attendus (noms des jauges, « DDR3 », « GTX 1070 », « FRÉQ. CPU », « TEMP PC »...).
- Consommation comparée à la 0.5.0 dans les mêmes conditions : environ 0,1 à 0,35 point de processeur en plus (par exemple 1,85 % contre 1,64 % en Fluide).
- Non vérifié : je n'ai pas pu **regarder** les nouveaux thèmes à l'écran (seulement contrôler les pixels et lire le texte), donc le **joli** reste à juger par vos yeux ; DDR4/DDR5, AMD, Intel graphique, Windows 11, PC vierge ; le vrai LibreHardwareMonitor ; le réglage réel du ventilateur avec les droits administrateur.

## v0.9.0

**Nouveautés**
- **Le nom de chaque composant dans sa carte**, en haut à droite : le processeur (« i7-4790K »), la carte graphique (« GTX 1070 ») et la mémoire vive avec sa **génération et sa vitesse** (« DDR3 1600 MHz »). DDR, DDR2, DDR3, DDR4 et DDR5 sont reconnues (ainsi que LPDDR3, 4 et 5). Dans une carte trop étroite, le nom est raccourci (« DDR3 ») ou masqué plutôt que de déborder sur le titre.
- **Température de la carte graphique** sous la jauge GPU.
- **Mémoire vidéo : « VRAM (GPU) »** à la place de « VRAM », pour que tout le monde comprenne qu'il s'agit de la mémoire de la carte graphique (jauge, overlay et graphique de la page Ventilateurs).
- **Fréquence réelle du processeur** (turbo compris, comme le Gestionnaire des tâches).

**Corrections**
- **La fréquence du processeur n'était jamais affichée** (la case « FRÉQ. CPU » restait sur « -- » et le « GHz » manquait sous la jauge) : la mesure n'était pas demandée au système. Elle est maintenant lue par les compteurs de Windows.
- **« TEMP ACPI » devenait incompréhensible** : renommé **« TEMP PC »** (température générale du PC donnée par Windows, approximative). Sous la jauge CPU, elle s'écrit « PC ~30 °C » pour ne pas la confondre avec la température du processeur.

**Numérotation** : passage en version 0.x (voir plus bas). Ce contenu était prévu comme « version finale » ; la v1.0 viendra après la vérification des bugs.

**Vérifié / non vérifié**
- Sur le PC de test : nom du processeur, mémoire (DDR3, 1600 MHz, identique à ce que donne Windows) et fréquence (environ 4,5 GHz en turbo) lus correctement.
- Des tests automatiques dessinent les cartes et vérifient la présence des noms dans les 9 vues à leur taille par défaut, et leur absence quand la carte est trop étroite.
- Non vérifié : DDR4 et DDR5 (testés sur des données types, pas sur du vrai matériel), AMD, Intel graphique, Windows 11, aspect réel à l'écran de tous les thèmes.

## v0.6.0

**Nouveauté : la température du processeur**
- Affichée **sous la jauge CPU** (à côté de la fréquence), dans la **case TEMP CPU**, dans l'**overlay**, et dans le **fichier CSV** (colonne `cpu_temp_c`).
- **Deux sources**, sans installer de pilote ni demander les droits administrateur : (1) un outil de capteurs déjà lancé, **LibreHardwareMonitor** ou **OpenHardwareMonitor**, avec son petit serveur web local activé (port 8085) : c'est la **vraie** température du processeur (« CPU Package » chez Intel, « Tctl/Tdie » chez AMD) ; (2) à défaut, les **zones thermiques ACPI** de Windows, **approximatives** (zone de la carte mère ou du boîtier), toujours affichées avec le signe **~** et le mot **ACPI** pour ne pas les confondre avec la température des cœurs.
- Le diagnostic prévient quand le processeur dépasse **90 °C** (uniquement avec une vraie lecture, jamais avec la zone ACPI).
- Game Pulse ne parle qu'à `127.0.0.1` (ce PC) pour lire l'outil de capteurs ; rien ne sort de l'ordinateur. Pas d'outil lancé : il revient à la valeur ACPI, sans ralentir (vérification au plus toutes les 10 secondes).

**Changement**
- La case « FRÉQ. CPU » devient « TEMP CPU » ; la fréquence du processeur reste écrite sous la jauge CPU.

**Vérifié / non vérifié**
- 125 tests automatiques réussis, dont la lecture d'un exemple de réponse d'outil de capteurs, le choix de la bonne valeur (Package, Tctl/Tdie, distances à TjMax ignorées), les valeurs absurdes, et un faux serveur local.
- Lecture ACPI essayée sur un vrai PC (Windows 10) : elle fonctionne, mais la valeur est presque fixe sur un PC de bureau (c'est la limite de cette source).
- Pas essayé avec le vrai LibreHardwareMonitor ni OpenHardwareMonitor.

## v0.5.0

**Nouveautés**
- **Toutes les cartes graphiques** : NVIDIA (toutes les mesures, comme avant), mais aussi **AMD, Intel** et les autres. Pour ces cartes, la charge et la mémoire vidéo sont lues par les compteurs de performance de Windows (la langue de Windows n'a pas d'importance). La température, la puissance, la fréquence et le ventilateur ne sont pas fournis par Windows pour ces cartes : ils restent en « N/A ». Le contrôle du ventilateur reste réservé aux cartes NVIDIA.
- **Plus de composant à installer** : le programme embarque ce dont il a besoin pour tourner sur un Windows 10 ou 11 neuf (plus de dépendance au runtime Visual C++).
- **Message clair au démarrage** : si l'affichage ne peut pas démarrer (pilote graphique trop ancien, machine virtuelle sans accélération), une fenêtre explique quoi faire au lieu de ne rien afficher.

**Corrections**
- **Graphiques illisibles selon le thème** : les couleurs des courbes ont été revues thème par thème. Dans chacun des 12 thèmes, chaque courbe a un contraste d'au moins 4,5 contre le fond (norme de lisibilité WCAG), et les trois courbes se distinguent nettement les unes des autres. Un test automatique garde ces règles.
- **Halo autour des gros traits** : le halo des jauges et des courbes est supprimé. Les traits sont nets, et le remplissage sous les courbes est plus discret.
- **Overlay** : un rectangle blanc pouvait apparaître à l'ouverture, avant la première image. L'overlay reste caché jusqu'à ce qu'il soit dessiné (mesuré : le blanc passe de 19 % de la surface à 4 % au tout premier instant, puis 0,6 %, qui est le texte).

**Consommation**
- Les mesures de la carte et des processus sont un peu moins fréquentes (4 fois par seconde et toutes les 2 secondes). Les jauges glissent de toute façon entre deux mesures.
- Fenêtre réduite avec l'overlay ouvert (cas d'un jeu en plein écran) : l'appli ne redessine que 5 fois par seconde.
## v0.4.2

**Corrections**
- **Ligne noire et halo autour de la fenêtre** (et de l'overlay) : Windows dessinait une ombre autour de la fenêtre et la bibliothèque décalait la zone de dessin d'un pixel, ce qui laissait une ligne sombre en haut, des coins noirs et un halo gris. L'ombre et le décalage sont supprimés. Mesuré sur un fond blanc : le bord de la fenêtre est maintenant net, sans liseré.
- **Bords pixelisés** : le fond arrondi de la fenêtre est maintenant dessiné avec un bord adouci (anticrénelage), les coins n'ont plus de marches d'escalier.

**Dépôt**
- `GamePulse-Setup.exe` (l'installateur) est maintenant à la racine du dépôt, visible dans la liste des fichiers, en plus de la page des releases.
## v0.4.1

**Nouveautés**
- **Page Ventilateurs** : un graphique de la carte graphique remplit la place libre. Il montre sur les 2 dernières minutes la **charge**, la **VRAM** et la **température** (l'axe va de 0 à 100 : en %, et en °C pour la température).

## v0.4.0

**Nouveautés**
- **Contrôle du ventilateur de la carte graphique** (page **Ventilateurs** du menu à trois traits) : curseur de vitesse, bouton **APPLIQUER** et bouton **AUTOMATIQUE**. Seul le ventilateur de la carte NVIDIA est concerné.
- **Protections** :
  - une vitesse trop basse pour la température du moment (zone rouge du curseur) est refusée : le ventilateur repasse tout de suite en automatique et un message « SURCHAUFFE » s'affiche. Il n'est pas possible de forcer ;
  - si la carte chauffe pendant un réglage manuel, le retour en automatique est immédiat ;
  - à partir de 85 °C, le réglage manuel est bloqué jusqu'à ce que la carte soit redescendue sous 80 °C ;
  - si Game Pulse se ferme ou plante, le ventilateur repasse en automatique ; un petit processus de garde fait la même chose si le programme est tué ;
  - si le retour en automatique est refusé par le pilote, le ventilateur est mis à 100 %.
- Le réglage demande les **droits administrateur** (Windows le impose) : un bouton relance Game Pulse en administrateur, sur la page Ventilateurs.

**Corrections**
- Les contours noirs autour de la fenêtre et de l'overlay (aux coins arrondis) sont supprimés.
## v0.3.1

**Nouveautés**
- **Installateur** : `GamePulse-Setup.exe`. Sans droits administrateur, avec raccourci Bureau et lancement au démarrage en option, désinstallation propre (les réglages sont supprimés seulement si tu le demandes, les enregistrements CSV jamais). La version portable s'appelle `GamePulse-Portable.exe`.
- **Plein écran** : quand la fenêtre est agrandie, toute l'interface grandit pour remplir l'écran (au lieu de rester petite au milieu). En revenant à la taille normale, la taille choisie est retrouvée.

**Corrections**
- **Plusieurs fenêtres** : double-cliquer plusieurs fois sur le programme ouvrait plusieurs fenêtres. Un seul Game Pulse tourne maintenant à la fois ; un nouveau lancement ramène la fenêtre déjà ouverte au premier plan.
- La position d'une fenêtre agrandie n'est plus enregistrée comme position de démarrage.
## v0.3.0

**Nouveautés**
- **Menu à gauche** : un bouton à trois traits, à gauche du logo, ouvre une liste de pages. Pour l'instant : **Tableau de bord** (l'affichage habituel) et **Ventilateurs**. La page Ventilateurs est vide : le contrôle des ventilateurs sera ajouté plus tard. Pour fermer le menu : clique en dehors, appuie sur Échap, ou choisis une page.

## v0.2.5

**Corrections**
- **Courbes qui « pètent un câble » au bout d'un moment** : quand la fenêtre était assez étroite, l'appli ne gardait qu'un point sur deux, et ce choix changeait à chaque nouvelle mesure. Les pics apparaissaient et disparaissaient d'une image à l'autre. Tous les points sont maintenant tracés, donc la courbe glisse sans sauter.

## v0.2.4

**Corrections**
- **Changer la taille (ou la vue) quand la fenêtre est agrandie** : la fenêtre quittait le plein écran mais reprenait son ancienne taille au lieu de la nouvelle. Elle repasse maintenant d'abord en taille normale, puis prend la taille choisie.

## v0.2.3

**Corrections**
- **Overlay** : quand on change la taille de l'interface avec l'overlay ouvert, le cadre suit maintenant la taille du texte (avant, le texte grossissait mais pas le cadre).
- **Carré vide** : les flèches ↓ et ↑ n'existent pas dans la police et s'affichaient comme un carré. Elles sont remplacées par du texte (« NET REÇU », « NET ENVOI »), et l'overlay affiche le débit sans flèche.

## v0.2.2

**Corrections**
- **Overlay** : il s'ouvrait trop grand et sa position était multipliée par le zoom à chaque ouverture, jusqu'à sortir de l'écran (l'overlay semblait ne plus fonctionner). Taille et position sont maintenant correctes, et une position enregistrée hors de l'écran est ignorée.
- **Économie** : quand la fenêtre est réduite, l'appli ne redessine presque plus.

## v0.2.1

**Corrections**
- **Jauges plus fluides** : les barres glissent maintenant doucement vers leur nouvelle valeur (moins d'une seconde pour une grande variation) au lieu de sauter d'un coup, par exemple de 42 à 100. Le mouvement ralentit en douceur à l'arrivée.

## v0.2.0

**Nouveautés**
- **Graphique réseau** façon Gestionnaire des tâches : débit reçu et envoyé de la carte principale (détectée automatiquement, nom affiché), en bits par seconde, avec une échelle qui s'adapte au trafic.
- **Panneaux de choix** : THÈME, VUE et TAILLE ouvrent un panneau avec des aperçus au lieu de passer au suivant à chaque clic. Les vues sont montrées en vignettes.
- **12 thèmes** (6 nouveaux) : Matrix, Ice, Lava, Aurora, Mono et Snow (un thème clair).
- **9 vues** (6 nouvelles) : Bandeau, Colonne, Courbes, Jauges XL, Réseau et Tableau. Chaque vue s'adapte à toutes les tailles de fenêtre.
- **Taille de la fenêtre** : 5 tailles (de 85 % à 165 %) qui agrandissent toute l'interface avec la fenêtre, limitées automatiquement par la taille de l'écran. Touches **+** et **-**.
- **Fluidité réglable** : Éco (20 images par seconde), Fluide (30, par défaut) et Max (60).
- **Raccourcis clavier** : T, V, S, +, -, P, O, R et Échap.
- **Barre de titre adaptative** : les boutons passent à la ligne quand la fenêtre est étroite.
- **Icône** et informations de version intégrées dans `GamePulse.exe`.
- L'overlay affiche aussi le débit réseau.

**Fluidité et performances**
- Mesures 4 fois par seconde (2 avant).
- Les jauges glissent à chaque image au lieu de sauter à chaque mesure.
- Les courbes glissent en continu (elles sont placées selon l'heure de chaque mesure) et sont allégées avant dessin.
- Les noms de processus trop longs sont coupés avec « … ».
- Les indicateurs réduisent leur texte pour tenir dans les cartes étroites.
- Quand rien ne bouge, l'affichage se redessine moins souvent.

**Corrections**
- La position de la fenêtre et de l'overlay est maintenant bien retenue quelle que soit la taille choisie.
- L'overlay ne « saute » plus quand on le déplace.

**Réglages** : deux nouveaux (`size`, `fps`). Le fichier d'une v0.1.0 est lu sans problème.

**Tests** : plus de 80 tests automatiques, dont le placement de chaque vue à plusieurs tailles de fenêtre.

## v0.1.0

Première version, écrite en Rust.

- Cinq jauges circulaires animées, courbes des deux dernières minutes, classement des processus, 7 indicateurs et diagnostic en français.
- Enregistrement des sessions en CSV avec un résumé.
- Overlay transparent, bouton ÉPINGLER, 6 thèmes, 3 vues.
- Fenêtre sans bordure Windows, déplaçable et redimensionnable. Réglages sauvegardés.
- Exécutable d'environ 5 Mo.
