# Veldra Mesh sur un serveur : interface web, Torznab et Docker

Cette branche ajoute à Veldra Mesh une **version serveur**, pour une machine
sans écran (Debian, NAS…) :

- **`veldra-web`** : l'interface de l'appli dans un navigateur, un point
  **Torznab** pour Prowlarr, Sonarr et Radarr, et le suivi du **port redirigé**
  par le VPN ;
- une **image Docker** (`veldrad` + `veldra-web`) et un **docker-compose** où
  tout passe par **gluetun** (ProtonVPN).

Le reste du dépôt est Veldra Mesh tel quel. Deux retouches seulement :
le trousseau peut ranger ses secrets dans un fichier (`VELDRA_SECRETS_FILE`),
et l'interface sait passer en mode web (`app/ui/js/web.js`).

---

## Installer (Docker, derrière gluetun)

Il te faut Docker avec compose, et une **offre payante ProtonVPN** (seule
celle-ci redirige un port).

### En une commande

Génère d'abord la configuration WireGuard (étape 1 ci-dessous), puis, sur le
serveur, avec ton compte habituel :

```sh
curl -fsSLo install-veldra.sh https://raw.githubusercontent.com/dobeyman/veldra-mesh/veldra-web/docker/install.sh
bash install-veldra.sh
```

Le script télécharge le fork dans `~/veldra-mesh`, demande la clé WireGuard
(sans l'afficher), génère le mot de passe et les clés, prend un port libre pour
l'interface, télécharge l'image publiée (ou la compile avec `--build`), démarre
tout, vérifie le VPN et le port redirigé, et regarde si ton Prowlarr joint
Veldra. Il finit par l'adresse de l'interface et les réglages de Prowlarr.
Le relancer met Veldra à jour sans toucher à `.env` ni aux données.

### À la main

1. Sur account.protonvpn.com › **WireGuard**, génère une configuration rien
   que pour Veldra, avec l'option **NAT-PMP (Port Forwarding)** cochée. Garde
   la valeur de `PrivateKey` : elle va dans `.env`, et nulle part ailleurs.
2. Sur le serveur :

   ```sh
   git clone -b veldra-web https://github.com/<ton-compte>/veldra-mesh.git
   cd veldra-mesh/docker
   cp .env.example .env
   nano .env            # clé WireGuard, mot de passe, clés (openssl rand -hex 24)
   mkdir -p data downloads partages gluetun
   sudo chown 1000:1000 data downloads partages   # ou ton PUID/PGID
   docker compose up -d --build
   ```

   La première compilation prend un moment (Rust). Pour l'éviter, utilise
   l'image publiée par le workflow du fork (`VELDRA_IMAGE` dans `.env`, puis
   `docker compose pull && docker compose up -d --no-build`).

3. Ouvre `http://<ip-du-serveur>:8080` (ou ton `VELDRA_WEB_PORT`), entre le
   mot de passe de l'interface, puis crée ton compte Veldra (pseudo + mot de
   passe) comme dans l'appli. Coche « Se souvenir de moi » pour ne pas le
   retaper.
4. Dans **Mes partages**, choisis des dossiers sous `/partages` ; les
   téléchargements de Veldra arrivent dans `/downloads`.

### Tu as déjà un gluetun

Un port redirigé ne sert qu'à un seul programme. Si celui de ton gluetun sert
déjà à qBittorrent (ou à un autre client torrent) :

- **le plus simple** : garde ce compose tel quel, avec une deuxième
  configuration WireGuard (une autre clé, NAT-PMP coché ; elle compte pour un
  appareil de ton offre). Veldra a son propre tunnel, `veldra-gluetun`, et son
  propre port. Si 8080 est déjà pris sur le serveur, change `VELDRA_WEB_PORT` ;
- **sans second tunnel** : retire le service `gluetun` et le `depends_on` de
  `veldrad`, mets `network_mode: "container:<ton gluetun>"` aux deux services,
  et retire `VELDRA_GLUETUN_URL` et `VELDRA_GLUETUN_APIKEY` : Veldra tourne
  alors sans port redirigé (sinon, il prendrait celui du client torrent). Si
  8080 est déjà pris dans ce tunnel, ajoute `VELDRA_WEB_LISTEN: 0.0.0.0:8081`
  à `veldra-web`, et publie ce port sur ton gluetun.

Si aucun client torrent n'utilise le port de ton gluetun, partage-le de la même
façon en gardant `VELDRA_GLUETUN_*`, et ajoute-lui `VPN_PORT_FORWARDING=on`,
`PORT_FORWARD_ONLY=on` et `HTTP_CONTROL_SERVER_AUTH_DEFAULT_ROLE` (voir le
compose).

## Brancher Prowlarr

Dans Prowlarr : **Indexers › Add Indexer › Generic Torznab**.

| Où tourne Prowlarr | URL |
| --- | --- |
| dans le tunnel de Veldra (`network_mode: service:gluetun`) | `http://localhost:8080/torznab` |
| autre conteneur, sur le réseau Docker de `veldra-gluetun` | `http://veldra-gluetun:8080/torznab` |
| ailleurs | `http://<ip-du-serveur>:<VELDRA_WEB_PORT>/torznab` |

Prowlarr dans un autre gluetun (celui de qBittorrent, par exemple) : prends
l'URL « ailleurs », et ajoute ton réseau local à `FIREWALL_OUTBOUND_SUBNETS`
de cet autre gluetun (par exemple `192.168.1.0/24`). Sinon, il ne voit pas le
serveur.

- **API Path** : `/api`
- **API Key** : la valeur de `VELDRA_TORZNAB_KEY`
- **Categories** : laisse les catégories proposées.

Teste, enregistre : Sonarr et Radarr reçoivent l'indexeur par la
synchronisation de Prowlarr. Les téléchargements partent ensuite de ton
client torrent habituel (qBittorrent…), avec le magnet de la fiche.

Ce que fait l'indexeur :

- recherche dans le titre et le nom du torrent ; séries filtrées par saison et
  épisode, films par année ;
- catégories Newznab : 2000 films (HD/UHD d'après le nom), 5000 séries,
  3000 musique, 7000 livres, 4000 logiciels et jeux, 8000 le reste ;
- si le catalogue trouve moins de 3 fiches, Veldra interroge aussi une
  vingtaine d'autres Veldra (30 s au plus) ; `VELDRA_TORZNAB_REMOTE=0` coupe ça ;
- les sources vues sur le DHT servent de nombre de seeders quand Veldra les a
  relevées.

## Port redirigé (ProtonVPN)

gluetun obtient un port de ProtonVPN, qui change parfois à la reconnexion.
`veldra-web` le lit chaque minute sur le serveur de contrôle de gluetun
(`127.0.0.1:8000`, protégé par `GLUETUN_APIKEY`) et le donne au moteur
torrent de Veldra (TCP et uTP). Le service relit ses ports au démarrage :
il s'arrête, Docker le relance, et le journal de `veldra-web` affiche
`port redirigé 4xxxx appliqué`.

Sans port redirigé, tout marche quand même : Veldra se comporte comme
derrière un CGNAT (recherche et téléchargements, peu de connexions entrantes).

Variante : faire pousser le port par gluetun
(`VPN_PORT_FORWARDING_UP_COMMAND`) vers
`POST http://127.0.0.1:8080/internal/port-forward?port={{PORT}}`, avec
l'en-tête `X-Veldra-Token: <VELDRA_PF_TOKEN>`. Ce point n'accepte que la
machine même.

## Sécurité

- Mot de passe obligatoire (8 caractères au moins), cookie `HttpOnly` et
  `SameSite=Strict`, en-tête `X-Veldra-Web` exigé pour tout ce qui change
  quelque chose ; 10 essais par quart d'heure au plus.
- **Ne publie pas le port 8080 sur Internet.** Passe par ton VPN (WireGuard…)
  ou un proxy HTTPS, avec `VELDRA_WEB_SECURE_COOKIE=1` et
  `VELDRA_WEB_PUBLIC_URL`.
- Torznab : clé API, et des liens de téléchargement signés (la clé n'apparaît
  pas dans les liens gardés par Prowlarr).
- Les secrets (clés TMDB…, « Se souvenir de moi ») sont dans
  `data/org.veldra.app` et `data/secrets.json` (droits 0600) : protège le
  dossier `data`.
- Comme dans tout client BitTorrent, ton adresse IP est visible des pairs :
  ici, c'est celle de ProtonVPN, et gluetun coupe tout si le tunnel tombe.

## Ce qui sort du serveur

Aucune télémétrie, aucun envoi au développeur. Tout passe par le VPN de
gluetun. Ce qui part, et vers qui :

- **pairs Veldra et DHT BitTorrent** (le principe du réseau) : ton adresse
  (celle du VPN), ton pseudo, tes clés publiques, les fiches que tu publies,
  et le texte d'une recherche qui trouve peu de fiches (posé à une vingtaine
  de Veldra ; `VELDRA_TORZNAB_REMOTE=0` le coupe pour Prowlarr) ;
- **trackers** inscrits dans les torrents que tu télécharges (ceux
  d'Archive.org, par exemple) ; Veldra n'en ajoute aucun à tes partages ;
- **Archive.org** : catalogue du domaine public (Réglages › Sources pour le
  couper) ;
- **services d'infos** (MusicBrainz, TVmaze, Deezer, iTunes, Open Library,
  Wikidata, Steam…, et TMDB ou IGDB avec tes clés) : le titre des fiches de
  ce serveur (tes partages, Archive.org), jamais celles reçues des pairs ;
- **GitHub** : la liste des plugins retirés, toutes les 6 heures (les mises
  à jour, elles, sont coupées par `VELDRA_UPDATES=off`) ;
- à ta demande seulement : YouTube (bande-annonce), Open-Meteo (météo de
  l'accueil), GitHub (FFmpeg), tes seedbox ou serveurs SSH, la lettre au
  créateur (chiffrée pour lui seul).

Un plugin de la Boutique n'a pas de réseau, sauf s'il demande la permission
« Internet » avant l'installation : n'installe que ceux de confiance.

## Différences avec l'appli de bureau

- **Choisir un dossier** : une fenêtre parcourt les dossiers du serveur
  (`VELDRA_WEB_ROOTS`, par défaut `/downloads` et `/partages`).
- **Enregistrer** une sauvegarde, un .torrent… : le fichier arrive dans les
  téléchargements du navigateur. **Restaurer** une sauvegarde ou choisir un
  .torrent : il est envoyé depuis le navigateur.
- Pas d'envoi vers la télé (elle se cherche sur le réseau local, invisible
  derrière le VPN), ni d'icône système ou de démarrage auto (Docker s'en
  charge). L'assistant des clés d'API ouvre une fenêtre de bureau : colle la
  clé à la main.
- **Mises à jour** : on met à jour l'image (voir plus bas).
  `VELDRA_UPDATES=off` coupe celles du service, pour que la version
  officielle ne remplace pas ce fork.
- **FFmpeg** (lecture compatible dans le navigateur) s'installe en un clic
  depuis l'appli, comme sur le bureau.

## Variables de `veldra-web`

| Variable | Rôle |
| --- | --- |
| `VELDRA_WEB_PASSWORD` | mot de passe de l'interface (obligatoire) |
| `VELDRA_WEB_AUTH=off` | aucun mot de passe (derrière un proxy qui authentifie) |
| `VELDRA_WEB_LISTEN` | adresse d'écoute, `0.0.0.0:8080` par défaut |
| `VELDRA_WEB_SECURE_COOKIE=1` | cookie réservé au HTTPS |
| `VELDRA_WEB_PUBLIC_URL` | adresse publique, pour les liens Torznab |
| `VELDRA_WEB_ROOTS` | dossiers parcourables, séparés par `:` |
| `VELDRA_WEB_UI_DIR` | fichiers de l'interface (`app/ui`) |
| `VELDRA_TORZNAB_KEY` | clé API Torznab ; sans elle, pas de Torznab |
| `VELDRA_TORZNAB_REMOTE=0` | ne pas interroger les autres Veldra |
| `VELDRA_GLUETUN_URL` | serveur de contrôle de gluetun (`http://127.0.0.1:8000`) |
| `VELDRA_GLUETUN_APIKEY` | sa clé d'API |
| `VELDRA_PF_TOKEN` | jeton du point `/internal/port-forward` (variante) |
| `VELDRA_DOWNLOAD_DIR` | dossier de téléchargement imposé au service |
| `VELDRA_UPDATES=off` | mises à jour du service désactivées |
| `VELDRA_SECRETS_FILE` | fichier des secrets, à donner aussi à `veldrad` |

`veldra-web` et `veldrad` doivent partager le dossier de données
(`XDG_DATA_HOME`, `/data` dans l'image) : le jeton de l'API locale, le
compte et les secrets y sont.

## Mettre à jour

```sh
cd veldra-mesh
git pull                     # l'officiel y est fusionné, l'historique n'est jamais réécrit
cd docker && docker compose up -d --build
```

Pour suivre toi-même la version officielle :

```sh
git remote add upstream https://github.com/Veldra-opensource/veldra-mesh.git
git fetch upstream && git merge upstream/main
python3 web/tools/gen_dispatch.py   # si l'appli a gagné ou perdu des commandes
cargo test -p veldra-web
```

## Comment c'est fait

- L'interface web est **celle de l'appli** (`app/ui`). Elle passe toujours
  par `api.js` ; en mode web (balise `<meta name="veldra-web">` ajoutée par
  le serveur), chaque commande part en `POST /api/cmd/<nom>`.
- Les **commandes** sont celles de l'appli de bureau
  (`app/src-tauri/src/*.rs`), compilées **sans modification** dans
  `veldra-web` : deux petits crates (`web/shims`) remplacent les quelques
  noms de Tauri qu'elles utilisent. Choisir un fichier reçoit le chemin
  choisi dans le navigateur ; enregistrer un fichier le propose au
  téléchargement.
- `web/src/dispatch.rs` est produit par `web/tools/gen_dispatch.py` à partir
  de la liste des commandes de l'appli ; `web/src/overrides.rs` contient les
  rares commandes propres au bureau (plein écran, assistant de clés…).
- Torznab (`web/src/torznab.rs`) lit le catalogue par l'API locale
  (`/v1/catalogue/search`, `/v1/catalogue/fiche/…`).

## Développer

```sh
cargo build -p veldrad -p veldra-web
XDG_DATA_HOME=/tmp/veldra VELDRA_SECRETS_FILE=/tmp/veldra/secrets.json ./target/debug/veldrad run &
XDG_DATA_HOME=/tmp/veldra VELDRA_SECRETS_FILE=/tmp/veldra/secrets.json \
  VELDRA_WEB_PASSWORD=essai-local VELDRA_TORZNAB_KEY=cle-torznab-locale \
  VELDRA_WEB_LISTEN=127.0.0.1:8080 ./target/debug/veldra-web
cargo test -p veldra-web -p veldra-tauri-shim
python3 web/tools/gen_dispatch.py --check
```
