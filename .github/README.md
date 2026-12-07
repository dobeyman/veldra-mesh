# Veldra Mesh, version serveur (fork)

Fork de [Veldra-opensource/veldra-mesh](https://github.com/Veldra-opensource/veldra-mesh)
pour faire tourner Veldra Mesh sur un **serveur sans écran** (Debian, NAS…),
derrière un VPN, et le brancher sur **Prowlarr, Sonarr et Radarr**.

- Branche `veldra-web` : la version officielle, plus les ajouts ci-dessous.
  Elle est tenue à jour en fusionnant l'officiel (jamais réécrite).
- Ce fork n'est pas maintenu par l'équipe de Veldra Mesh. Pour l'appli
  elle-même, voir le [README officiel](https://github.com/dobeyman/veldra-mesh/blob/veldra-web/README.md).

## Ce que le fork ajoute

| | Officiel | Ce fork |
| --- | --- | --- |
| Appli de bureau (Windows, Linux) | oui | oui, inchangée |
| Service sur serveur ou NAS (Docker) | oui, piloté depuis l'appli de bureau | oui |
| **Interface web** : toute l'appli dans un navigateur | non | **oui** |
| **Torznab** pour Prowlarr, Sonarr, Radarr | prévu (#61) | **oui** |
| **Docker derrière gluetun** (ProtonVPN) | non | **oui** |
| **Port redirigé par le VPN** suivi automatiquement | non | **oui** |
| Secrets dans un fichier, sans trousseau de bureau | non | **oui** |

- **veldra-web** : un petit service qui sert l'interface de l'appli dans le
  navigateur, protégée par un mot de passe. Les commandes de l'appli de bureau y
  sont reprises telles quelles. Choisir un dossier ouvre une fenêtre qui parcourt
  les dossiers du serveur ; sauvegardes et .torrent arrivent dans les
  téléchargements du navigateur.
- **Torznab** : Prowlarr cherche dans le catalogue Veldra comme dans un
  indexeur (séries par saison et épisode, films par année). Les téléchargements
  partent de ton client torrent habituel, avec le magnet de la fiche.
- **gluetun** : tout le trafic de Veldra passe par le VPN. Avec ProtonVPN, le
  port redirigé est donné au moteur torrent à chaque changement.
- **Docker** : une image (`veldrad` + `veldra-web`) et un `docker-compose.yml`
  prêt à remplir.

## Installer

Avec une configuration WireGuard ProtonVPN rien que pour Veldra (NAT-PMP
coché), sur le serveur :

```sh
curl -fsSLo install-veldra.sh https://raw.githubusercontent.com/dobeyman/veldra-mesh/veldra-web/docker/install.sh
bash install-veldra.sh
```

Le script demande la clé, génère le reste, démarre tout et affiche les réglages
de Prowlarr. Le relancer met à jour. Ou à la main :

```sh
git clone -b veldra-web https://github.com/dobeyman/veldra-mesh.git
cd veldra-mesh/docker
cp .env.example .env      # clé WireGuard ProtonVPN, mot de passe, clés
mkdir -p data downloads partages gluetun && sudo chown 1000:1000 data downloads partages
docker compose up -d --build
```

Puis `http://<ip-du-serveur>:8080`. Dans Prowlarr : *Generic Torznab*, URL
`http://<ip-du-serveur>:8080/torznab`, API Path `/api`, clé `VELDRA_TORZNAB_KEY`.

Tu as déjà un gluetun pour qBittorrent ? Prends une deuxième clé WireGuard pour
Veldra : chaque tunnel garde son port redirigé, et le conteneur s'appelle
`veldra-gluetun` pour ne pas gêner le tien
([détails](https://github.com/dobeyman/veldra-mesh/blob/veldra-web/web/README.md#tu-as-déjà-un-gluetun)).

Mode d'emploi complet, variables, sécurité et « ce qui sort du serveur » :
**[web/README.md](https://github.com/dobeyman/veldra-mesh/blob/veldra-web/web/README.md)**.

## Ce qui change dans le code officiel

Presque rien, pour suivre l'officiel sans peine :

- `crates/veldra-core/src/keychain.rs` : `VELDRA_SECRETS_FILE` range les
  secrets dans un fichier privé (0600) quand il n'y a pas de trousseau ;
- `app/ui/js/api.js`, `desktop/boutique-common.js`, `plugins/host.js` : le mode
  web de l'interface (quelques lignes) ;
- `Cargo.toml` : les nouveaux crates.

Tout le reste est nouveau et à part : `web/` (veldra-web), `docker/`,
`app/ui/js/web.js`, `app/ui/css/web.css`, `.github/workflows/docker-web.yml`.

## Sécurité

- Pas de télémétrie, rien n'est envoyé au développeur ; la liste de ce qui sort
  du serveur, et vers qui, est dans
  [web/README.md](https://github.com/dobeyman/veldra-mesh/blob/veldra-web/web/README.md#ce-qui-sort-du-serveur).
- Ne publie pas le port 8080 sur Internet : passe par ton VPN ou un proxy HTTPS.
- Les correctifs de sécurité de l'officiel arrivent par fusion (0.3.4 incluse).

## Licence

GNU GPL version 3, comme Veldra Mesh. Voir [LICENSE](https://github.com/dobeyman/veldra-mesh/blob/veldra-web/LICENSE).
