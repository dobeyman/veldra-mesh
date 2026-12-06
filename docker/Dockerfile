# syntax=docker/dockerfile:1.7
#
# Veldra Mesh pour serveur : `veldrad` (le nœud pair à pair) et `veldra-web`
# (interface web + Torznab), dans une seule image. Le compose lance deux
# conteneurs de cette image derrière gluetun : voir docker/docker-compose.yml
# et web/README.md.
#
# Construire depuis la racine du dépôt :
#   docker build -f docker/Dockerfile -t veldra-mesh-web .
#
# Le dossier .git est utile à la compilation : la version et le numéro de
# build en sont tirés (voir crates/veldra-core/build.rs).

FROM rust:1.97-bookworm AS build
WORKDIR /src
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,target=/src/target,sharing=locked \
    cargo build --release --locked -p veldrad -p veldra-web \
    && mkdir -p /out \
    && cp target/release/veldrad target/release/veldra-web /out/

FROM debian:bookworm-slim
# xz-utils : Veldra installe lui-même FFmpeg à la demande (lecture
# compatible dans le navigateur), archive .tar.xz vérifiée par SHA-256.
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates tini xz-utils \
    && rm -rf /var/lib/apt/lists/*
RUN groupadd --system --gid 1000 veldra \
    && useradd --system --uid 1000 --gid veldra --home-dir /data --shell /usr/sbin/nologin veldra \
    && mkdir -p /data /downloads /partages \
    && chown veldra:veldra /data /downloads /partages
# Binaires appartenant à root : le service ne peut pas les remplacer lui-même
# (une mise à jour officielle n'écrase pas ce fork).
COPY --from=build /out/veldrad /out/veldra-web /usr/local/bin/
COPY app/ui /usr/share/veldra-web/ui
ENV HOME=/data \
    XDG_DATA_HOME=/data \
    VELDRA_SECRETS_FILE=/data/secrets.json \
    VELDRA_WEB_UI_DIR=/usr/share/veldra-web/ui \
    VELDRA_WEB_LISTEN=0.0.0.0:8080 \
    VELDRA_WEB_ROOTS=/downloads:/partages \
    VELDRA_DOWNLOAD_DIR=/downloads \
    VELDRA_UPDATES=off
USER veldra
VOLUME ["/data", "/downloads"]
EXPOSE 8080
ENTRYPOINT ["/usr/bin/tini", "--"]
CMD ["veldrad", "run"]
