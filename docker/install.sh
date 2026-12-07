#!/usr/bin/env bash
# Installe ou met à jour Veldra Mesh (version serveur) derrière son propre
# gluetun ProtonVPN, à côté de ce qui tourne déjà (autre gluetun, qBittorrent,
# Prowlarr…). À lancer sur le serveur, avec ton compte habituel :
#
#   curl -fsSLo install-veldra.sh https://raw.githubusercontent.com/dobeyman/veldra-mesh/veldra-web/docker/install.sh
#   bash install-veldra.sh            # image publiée sur GitHub (rapide)
#   bash install-veldra.sh --build    # compile l'image sur le serveur (long)
#
# Le script demande la clé WireGuard (sans l'afficher) et génère le reste.
# Le relancer met à jour Veldra sans toucher à .env ni aux données.
# Variables facultatives : VELDRA_DIR (dossier, défaut ~/veldra-mesh),
# SERVER_COUNTRIES (pays des serveurs VPN), VELDRA_WEB_PORT (port de
# l'interface web).

set -euo pipefail

REPO=${VELDRA_REPO:-https://github.com/dobeyman/veldra-mesh.git}
BRANCH=${VELDRA_BRANCH:-veldra-web}
IMAGE=ghcr.io/dobeyman/veldra-mesh-web:latest
PACKAGE_SETTINGS=https://github.com/users/dobeyman/packages/container/veldra-mesh-web/settings
GLUETUN=veldra-gluetun
BUILD=0

for arg in "$@"; do
    case $arg in
        --build) BUILD=1 ;;
        -h | --help)
            sed -n '2,15p' "$0"
            exit 0
            ;;
        *)
            echo "Option inconnue : $arg (voir --help)" >&2
            exit 2
            ;;
    esac
done

say() { printf '\033[1;36m==>\033[0m %s\n' "$*"; }
warn() { printf '\033[1;33m /!\\\033[0m %s\n' "$*" >&2; }
die() {
    printf '\033[1;31mErreur :\033[0m %s\n' "$*" >&2
    exit 1
}
have() { command -v "$1" >/dev/null 2>&1; }

# ── Compte qui possédera les fichiers (le tien, même lancé avec sudo) ──────
if [ "$(id -u)" -eq 0 ]; then
    [ -n "${SUDO_USER:-}" ] && [ "$SUDO_USER" != root ] ||
        die "lance ce script avec ton compte habituel, pas root (il demandera sudo si besoin)"
    TARGET_USER=$SUDO_USER
else
    TARGET_USER=$(id -un)
fi
TARGET_UID=$(id -u "$TARGET_USER")
TARGET_GID=$(id -g "$TARGET_USER")
TARGET_HOME=$(getent passwd "$TARGET_USER" | cut -d: -f6)
DIR=${VELDRA_DIR:-$TARGET_HOME/veldra-mesh}

as_user() {
    if [ "$(id -u)" -eq 0 ]; then sudo -u "$TARGET_USER" -- "$@"; else "$@"; fi
}
as_root() {
    if [ "$(id -u)" -eq 0 ]; then "$@"; else sudo "$@"; fi
}

# ── Outils ─────────────────────────────────────────────────────────────────
for tool in git curl awk sed; do
    have "$tool" || die "$tool manque : sudo apt install $tool"
done
have docker || die "Docker manque : https://docs.docker.com/engine/install/debian/"
if docker info >/dev/null 2>&1; then
    DOCKER=(docker)
elif have sudo && sudo docker info >/dev/null 2>&1; then
    DOCKER=(sudo docker)
else
    die "impossible de parler à Docker : ajoute $TARGET_USER au groupe docker, ou installe sudo"
fi
dk() { "${DOCKER[@]}" "$@"; }
dk compose version >/dev/null 2>&1 ||
    die "docker compose manque : sudo apt install docker-compose-plugin"

rand_hex() {
    if have openssl; then
        openssl rand -hex "$1"
    else
        head -c "$1" /dev/urandom | od -An -tx1 | tr -d ' \n'
    fi
}
rand_pass() {
    if have openssl; then
        openssl rand -base64 30 | tr -dc 'A-Za-z0-9' | cut -c1-20
    else
        rand_hex 10
    fi
}

running=$(dk ps --format '{{.Names}}')
gluetuns=$(dk ps --format '{{.Names}}  ({{.Image}})' | grep -i gluetun || true)
if [ -n "$gluetuns" ]; then
    say "gluetun déjà présents (on n'y touche pas) :"
    printf '%s\n' "$gluetuns" | sed 's/^/      /'
fi

# ── Dépôt ──────────────────────────────────────────────────────────────────
if [ -d "$DIR/.git" ]; then
    say "Mise à jour du dépôt : $DIR"
    if ! as_user git -C "$DIR" pull --quiet --ff-only origin "$BRANCH" 2>/dev/null; then
        # Historique réécrit côté GitHub : on se recale, sauf modifs locales.
        [ -z "$(as_user git -C "$DIR" status --porcelain --untracked-files=no)" ] ||
            die "des fichiers du dépôt ont été modifiés à la main : git -C $DIR status"
        as_user git -C "$DIR" fetch --quiet --depth 1 origin "$BRANCH"
        as_user git -C "$DIR" reset --quiet --hard FETCH_HEAD
    fi
else
    [ ! -e "$DIR" ] || die "$DIR existe et n'est pas un dépôt git : choisis un autre dossier avec VELDRA_DIR=…"
    say "Téléchargement du fork dans $DIR"
    as_user git clone --quiet --depth 1 -b "$BRANCH" "$REPO" "$DIR"
fi
cd "$DIR/docker"

# ── .env (gardé tel quel s'il existe ; seuls les vides sont remplis) ───────
NEW_ENV=0
if [ ! -f .env ]; then
    as_user cp .env.example .env
    NEW_ENV=1
fi
chmod 600 .env

get_env() {
    sed -n "s/^$1=//p" .env | tail -n 1 | sed -e "s/^['\"]//" -e "s/['\"]\$//"
}
set_env() {
    (
        umask 077
        KEY=$1 VAL=$2 awk '
            BEGIN { k = ENVIRON["KEY"]; v = ENVIRON["VAL"] }
            index($0, k "=") == 1 { if (!done) print k "=" v; done = 1; next }
            { print }
            END { if (!done) print k "=" v }
        ' .env >.env.tmp
    )
    cat .env.tmp >.env
    rm -f .env.tmp
}

if [ -z "$(get_env WIREGUARD_PRIVATE_KEY)" ]; then
    key=${WIREGUARD_PRIVATE_KEY:-}
    if [ -z "$key" ]; then
        [ -r /dev/tty ] ||
            die "pas de terminal pour demander la clé : remplis WIREGUARD_PRIVATE_KEY dans $DIR/docker/.env"
        echo "Clé privée WireGuard de Veldra : la valeur de PrivateKey dans la config"
        echo "ProtonVPN créée pour Veldra (pas celle de ton autre gluetun)."
    fi
    tries=0
    while :; do
        if [ -z "$key" ]; then
            printf "Colle-la puis Entrée (rien ne s'affiche) : " >/dev/tty
            IFS= read -rs key </dev/tty || true
            echo >/dev/tty
        fi
        key=$(printf '%s' "$key" | tr -d '[:space:]')
        key=${key#PrivateKey=}
        [[ $key =~ ^[A-Za-z0-9+/]{43}=$ ]] && break
        tries=$((tries + 1))
        [ "$tries" -lt 3 ] || die "clé WireGuard invalide (44 caractères, finit par =)"
        echo "Ce n'est pas une clé WireGuard (44 caractères, finit par =). Réessaie." >/dev/tty
        key=""
    done
    set_env WIREGUARD_PRIVATE_KEY "$key"
    unset key
fi

PASS_NEW=0
if [ -z "$(get_env VELDRA_WEB_PASSWORD)" ]; then
    set_env VELDRA_WEB_PASSWORD "$(rand_pass)"
    PASS_NEW=1
fi
[ -n "$(get_env VELDRA_TORZNAB_KEY)" ] || set_env VELDRA_TORZNAB_KEY "$(rand_hex 24)"
[ -n "$(get_env GLUETUN_APIKEY)" ] || set_env GLUETUN_APIKEY "$(rand_hex 24)"
[ -z "${SERVER_COUNTRIES:-}" ] || set_env SERVER_COUNTRIES "$SERVER_COUNTRIES"
if [ "$NEW_ENV" = 1 ]; then
    set_env PUID "$TARGET_UID"
    set_env PGID "$TARGET_GID"
fi

# Port de l'interface : 8080, ou le premier libre après (qBittorrent le prend
# souvent). Choisi une seule fois, à la création de .env.
port_busy() {
    local published
    if have ss && [ -n "$(ss -Htln "sport = :$1" 2>/dev/null)" ]; then
        return 0
    fi
    published=$(dk ps --format '{{.Ports}}')
    case $published in *":$1->"*) return 0 ;; esac
    return 1
}
if [ -n "${VELDRA_WEB_PORT:-}" ]; then
    set_env VELDRA_WEB_PORT "$VELDRA_WEB_PORT"
elif [ "$NEW_ENV" = 1 ]; then
    port=8080
    while port_busy "$port"; do
        port=$((port + 1))
        [ "$port" -le 8099 ] ||
            die "aucun port libre entre 8080 et 8099 : choisis-en un avec VELDRA_WEB_PORT=…"
    done
    [ "$port" = 8080 ] || say "Le port 8080 est déjà pris : l'interface sera sur le port $port."
    set_env VELDRA_WEB_PORT "$port"
fi
WEB_PORT=$(get_env VELDRA_WEB_PORT)
WEB_PORT=${WEB_PORT:-8080}

# ── Dossiers ───────────────────────────────────────────────────────────────
PUID=$(get_env PUID)
PUID=${PUID:-1000}
PGID=$(get_env PGID)
PGID=${PGID:-1000}
DOWNLOADS=$(get_env DOWNLOADS_DIR)
DOWNLOADS=${DOWNLOADS:-./downloads}
SHARES=$(get_env SHARES_DIR)
SHARES=${SHARES:-./partages}
for d in data gluetun "$DOWNLOADS" "$SHARES"; do
    [ -d "$d" ] || as_user mkdir -p "$d" 2>/dev/null || as_root mkdir -p "$d"
done
for d in data "$DOWNLOADS" "$SHARES"; do
    [ "$(stat -c %u "$d")" = "$PUID" ] && continue
    case $d in
        data | ./downloads | ./partages)
            say "$d n'appartient pas à $PUID : chown (sudo)"
            as_root chown "$PUID:$PGID" "$d"
            ;;
        *) warn "$d n'appartient pas à l'utilisateur $PUID : Veldra ne pourra peut-être pas y écrire." ;;
    esac
done

# ── Image et démarrage ─────────────────────────────────────────────────────
if [ "$BUILD" = 0 ] && [ "$(uname -m)" != x86_64 ]; then
    warn "L'image publiée est seulement pour x86_64 (ici $(uname -m)) : compilation sur le serveur."
    BUILD=1
fi
if [ "$BUILD" = 1 ]; then
    say "Compilation de l'image sur le serveur (20 à 40 min la première fois)…"
    dk compose build
else
    [ -n "$(get_env VELDRA_IMAGE)" ] || set_env VELDRA_IMAGE "$IMAGE"
    say "Téléchargement des images…"
    log=$(mktemp)
    if ! dk compose pull 2>&1 | tee "$log"; then
        if grep -qiE 'denied|unauthorized|forbidden' "$log"; then
            rm -f "$log"
            warn "L'image de Veldra n'est pas publique sur GitHub."
            echo "  Rends-la publique (Danger Zone › Change visibility › Public) :"
            echo "    $PACKAGE_SETTINGS"
            echo "  puis relance ce script. Ou compile-la ici : bash $0 --build"
            exit 3
        fi
        rm -f "$log"
        die "docker compose pull a échoué (voir ci-dessus)."
    fi
    rm -f "$log"
fi

say "Démarrage de gluetun, puis de Veldra…"
if ! dk compose up -d --no-build; then
    dk logs --tail 30 "$GLUETUN" 2>&1 | sed 's/^/      /' || true
    die "le démarrage a échoué. Si gluetun ne se connecte pas, vérifie la clé WireGuard dans $DIR/docker/.env (NAT-PMP coché), puis relance."
fi

status=absent
for _ in $(seq 1 60); do
    status=$(dk inspect -f '{{if .State.Health}}{{.State.Health.Status}}{{else}}{{.State.Status}}{{end}}' "$GLUETUN" 2>/dev/null || echo absent)
    [ "$status" = healthy ] && break
    sleep 3
done
if [ "$status" != healthy ]; then
    dk logs --tail 30 "$GLUETUN" 2>&1 | sed 's/^/      /' || true
    die "gluetun n'est pas connecté (état : $status). Vérifie la clé WireGuard dans $DIR/docker/.env, puis relance."
fi
say "VPN connecté."

FORWARDED=""
APIKEY=$(get_env GLUETUN_APIKEY)
for _ in $(seq 1 40); do
    FORWARDED=$(dk exec "$GLUETUN" wget -qO- --header "X-API-Key: $APIKEY" \
        http://127.0.0.1:8000/v1/portforward 2>/dev/null |
        sed -n 's/.*"port":\([0-9][0-9]*\).*/\1/p' || true)
    [ -n "$FORWARDED" ] && [ "$FORWARDED" != 0 ] && break
    FORWARDED=""
    sleep 3
done
if [ -n "$FORWARDED" ]; then
    say "Port redirigé par ProtonVPN : $FORWARDED"
    applied=0
    for _ in $(seq 1 50); do
        logs=$(dk compose logs --no-color veldra-web 2>&1 || true)
        case $logs in
            *"port redirigé $FORWARDED appliqué"* | *"port redirigé $FORWARDED déjà appliqué"*)
                applied=1
                break
                ;;
        esac
        sleep 3
    done
    if [ "$applied" = 1 ]; then
        say "Port $FORWARDED donné au moteur torrent de Veldra."
    else
        warn "veldra-web n'a pas encore appliqué le port (il vérifie chaque minute) : docker compose logs veldra-web"
    fi
else
    warn "Pas de port redirigé : vérifie que la config WireGuard a NAT-PMP. Veldra marche quand même, avec moins de connexions entrantes."
fi

web_ok=0
for _ in $(seq 1 30); do
    if curl -fsS -o /dev/null --max-time 3 "http://127.0.0.1:$WEB_PORT/healthz"; then
        web_ok=1
        break
    fi
    sleep 2
done
[ "$web_ok" = 1 ] || warn "l'interface web ne répond pas encore : docker compose logs veldra-web"

# ── Prowlarr ───────────────────────────────────────────────────────────────
IP=$(ip -4 route get 1.1.1.1 2>/dev/null | awk '{ for (i = 1; i < NF; i++) if ($i == "src") { print $(i + 1); exit } }' || true)
[ -n "$IP" ] || IP=$(hostname -I 2>/dev/null | awk '{ print $1 }')
CIDR=$(ip -4 -o addr show 2>/dev/null | awk -v ip="$IP" 'index($4, ip "/") == 1 { print $4; exit }' || true)
LAN=""
if [ -n "$CIDR" ] && have python3; then
    LAN=$(python3 -c 'import ipaddress, sys; print(ipaddress.ip_interface(sys.argv[1]).network)' "$CIDR" 2>/dev/null || true)
fi
[ -n "$LAN" ] || LAN="${IP%.*}.0/24"
TORZNAB_URL="http://$IP:$WEB_PORT/torznab"

PROWLARR=$(printf '%s\n' "$running" | grep -i -m1 prowlarr || true)
prowlarr_note=""
if [ -n "$PROWLARR" ]; then
    code=$(dk exec "$PROWLARR" curl -s -o /dev/null -w '%{http_code}' --max-time 5 "http://$IP:$WEB_PORT/healthz" 2>/dev/null || true)
    if [ "$code" = 200 ]; then
        prowlarr_note="Prowlarr ($PROWLARR) joint bien Veldra."
    else
        mode=$(dk inspect -f '{{.HostConfig.NetworkMode}}' "$PROWLARR" 2>/dev/null || true)
        tunnel=""
        case $mode in
            container:*) tunnel=$(dk inspect -f '{{.Name}}' "${mode#container:}" 2>/dev/null | sed 's#^/##' || true) ;;
        esac
        if [ -n "$tunnel" ]; then
            current=$(dk inspect -f '{{range .Config.Env}}{{println .}}{{end}}' "$tunnel" 2>/dev/null |
                sed -n 's/^FIREWALL_OUTBOUND_SUBNETS=//p' || true)
            prowlarr_note="Prowlarr ($PROWLARR) passe par $tunnel, qui ne laisse pas sortir vers ton réseau local.
      Ajoute à $tunnel, dans son compose : FIREWALL_OUTBOUND_SUBNETS=${current:+$current,}$LAN
      puis recrée-le (docker compose up -d) : ses conteneurs sont coupés quelques secondes."
        else
            prowlarr_note="Prowlarr ($PROWLARR) ne joint pas $TORZNAB_URL (réponse : ${code:-aucune}) : vérifie le pare-feu du serveur."
        fi
    fi
fi

# ── Résumé ─────────────────────────────────────────────────────────────────
echo
say "Veldra tourne. À noter (tout est aussi dans $DIR/docker/.env) :"
echo
echo "  Interface web   http://$IP:$WEB_PORT"
if [ "$PASS_NEW" = 1 ]; then
    echo "  Mot de passe    $(get_env VELDRA_WEB_PASSWORD)"
else
    echo "  Mot de passe    inchangé (VELDRA_WEB_PASSWORD dans .env)"
fi
echo "  Port redirigé   ${FORWARDED:-aucun pour le moment}"
echo
echo "  Prowlarr › Indexers › Add Indexer › Generic Torznab"
echo "    URL           $TORZNAB_URL"
echo "    API Path      /api"
echo "    API Key       $(get_env VELDRA_TORZNAB_KEY)"
[ -z "$prowlarr_note" ] || printf '    %s\n' "$prowlarr_note"
echo
echo "  Ensuite : ouvre l'interface et crée ton compte Veldra (pseudo + mot de passe)."
echo "  Journaux : cd $DIR/docker && docker compose logs -f"
echo "  Mise à jour : relance ce script."
