//! Point Torznab : Prowlarr (puis Sonarr, Radarr…) cherche dans le
//! catalogue de Veldra Mesh comme dans un indexeur.
//!
//! - `GET /torznab/api?t=caps` : capacités et catégories ;
//! - `t=search|tvsearch|movie|music|book` : recherche dans le catalogue
//!   (et chez les autres Veldra si le catalogue trouve peu de fiches) ;
//! - chaque résultat pointe vers `/torznab/dl/<fiche>/<signature>`, qui
//!   redirige vers le magnet (comme Jackett pour les sites sans .torrent),
//!   et porte aussi l'attribut `magneturl`.
//!
//! Les téléchargements partent ensuite du client torrent habituel
//! (qBittorrent…), pas de Veldra.

use std::collections::{BTreeSet, HashMap};
use std::fmt::Write as _;
use std::sync::Arc;

use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::proxy::service;
use crate::xml::{escape, rfc2822};

/// Résultats par page : `limit` par défaut et au plus.
const DEFAULT_LIMIT: u32 = 50;
const MAX_LIMIT: u32 = 100;
/// Fiches lues en même temps auprès du service.
const PARALLEL: usize = 8;
/// En dessous de ce nombre de fiches, on demande aussi aux autres Veldra.
const FEW: u32 = 3;

pub struct Search {
    pub mode: Mode,
    pub query: String,
    pub cats: Vec<u32>,
    pub season: Option<u16>,
    pub episode: Option<u16>,
    pub offset: u32,
    pub limit: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Search,
    Tv,
    Movie,
    Music,
    Book,
}

/// Erreurs Torznab : code et message, en XML.
pub fn error(code: u32, description: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<error code=\"{code}\" description=\"{}\"/>\n",
        escape(description)
    )
}

/// Catégories Newznab d'une fiche Veldra.
pub fn newznab_cats(category: &str, release: &str) -> Vec<u32> {
    let lower = release.to_lowercase();
    let uhd = ["2160p", "4k", "uhd"].iter().any(|k| lower.contains(k));
    let hd = ["1080p", "720p", "1080i"].iter().any(|k| lower.contains(k));
    let sd = ["480p", "576p", "dvdrip", "xvid"]
        .iter()
        .any(|k| lower.contains(k));
    let sub = |base: u32| {
        if uhd {
            vec![base, base + 45]
        } else if hd {
            vec![base, base + 40]
        } else if sd {
            vec![base, base + 30]
        } else {
            vec![base]
        }
    };
    match category {
        "film" => sub(2000),
        "serie" => sub(5000),
        "musique" => vec![3000],
        "livre" => vec![7000, 7020],
        "document" => vec![7000],
        "logiciel" => vec![4000],
        "jeu" => vec![4000, 4050],
        _ => vec![8000],
    }
}

/// Catégories Veldra demandées par une liste de catégories Newznab.
pub fn veldra_cats(cats: &[u32]) -> BTreeSet<&'static str> {
    let mut out = BTreeSet::new();
    for &c in cats {
        match c {
            2000..=2999 => {
                out.insert("film");
            }
            5000..=5999 => {
                out.insert("serie");
            }
            3000..=3999 => {
                out.insert("musique");
            }
            7020 => {
                out.insert("livre");
            }
            7000..=7999 => {
                out.insert("livre");
                out.insert("document");
            }
            4050 | 1000..=1999 => {
                out.insert("jeu");
            }
            4000 => {
                out.insert("logiciel");
                out.insert("jeu");
            }
            4001..=4999 => {
                out.insert("logiciel");
            }
            8000..=8999 => {
                out.insert("image");
                out.insert("autre");
            }
            _ => {}
        }
    }
    out
}

pub fn caps(base: &str) -> String {
    let mut x = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<caps>\n");
    let _ = writeln!(
        x,
        "  <server version=\"1.0\" title=\"Veldra Mesh\" strapline=\"Catalogue pair à pair Veldra Mesh\" url=\"{}/\"/>",
        escape(base)
    );
    let _ = writeln!(
        x,
        "  <limits max=\"{MAX_LIMIT}\" default=\"{DEFAULT_LIMIT}\"/>"
    );
    x.push_str("  <registration available=\"no\" open=\"no\"/>\n");
    x.push_str("  <searching>\n");
    x.push_str("    <search available=\"yes\" supportedParams=\"q\"/>\n");
    x.push_str("    <tv-search available=\"yes\" supportedParams=\"q,season,ep\"/>\n");
    x.push_str("    <movie-search available=\"yes\" supportedParams=\"q\"/>\n");
    x.push_str("    <music-search available=\"yes\" supportedParams=\"q\"/>\n");
    x.push_str("    <audio-search available=\"yes\" supportedParams=\"q\"/>\n");
    x.push_str("    <book-search available=\"yes\" supportedParams=\"q\"/>\n");
    x.push_str("  </searching>\n  <categories>\n");
    type Category = (u32, &'static str, &'static [(u32, &'static str)]);
    let tree: [Category; 6] = [
        (
            2000,
            "Movies",
            &[
                (2030, "Movies/SD"),
                (2040, "Movies/HD"),
                (2045, "Movies/UHD"),
            ],
        ),
        (
            5000,
            "TV",
            &[(5030, "TV/SD"), (5040, "TV/HD"), (5045, "TV/UHD")],
        ),
        (3000, "Audio", &[]),
        (7000, "Books", &[(7020, "Books/EBook")]),
        (4000, "PC", &[(4050, "PC/Games")]),
        (8000, "Other", &[]),
    ];
    for (id, name, subs) in tree {
        if subs.is_empty() {
            let _ = writeln!(x, "    <category id=\"{id}\" name=\"{name}\"/>");
            continue;
        }
        let _ = writeln!(x, "    <category id=\"{id}\" name=\"{name}\">");
        for (sid, sname) in subs {
            let _ = writeln!(x, "      <subcat id=\"{sid}\" name=\"{sname}\"/>");
        }
        x.push_str("    </category>\n");
    }
    x.push_str("  </categories>\n</caps>\n");
    x
}

/// Signature d'un lien de téléchargement : la clé n'apparaît pas dans les
/// liens gardés par Prowlarr, Sonarr…
pub fn link_signature(key: &str, id: &str) -> String {
    let digest = Sha256::digest(format!("veldra-torznab\0{key}\0{id}").as_bytes());
    hex::encode(&digest[..16])
}

/// Corps d'une fiche détaillée : aplati au premier niveau par le service
/// (`#[serde(flatten)]`), ou sous `body` selon les versions.
fn fiche_body(detail: &Value) -> &Value {
    if detail.get("body").is_some_and(Value::is_object) {
        &detail["body"]
    } else {
        detail
    }
}

/// Saison et épisode lus dans un nom de release : « S01E02 », « S01 »,
/// « 1x02 ».
pub fn parse_episode(name: &str) -> (Option<u16>, Option<u16>) {
    let b = name.as_bytes();
    let digits = |from: usize, max: usize| {
        let end = (from..b.len().min(from + max))
            .take_while(|&i| b[i].is_ascii_digit())
            .last()
            .map_or(from, |i| i + 1);
        let value = std::str::from_utf8(&b[from..end])
            .ok()?
            .parse::<u16>()
            .ok()?;
        Some((value, end))
    };
    let boundary = |i: usize| i == 0 || !b[i - 1].is_ascii_alphanumeric();
    for i in 0..b.len() {
        if !boundary(i) {
            continue;
        }
        if b[i].eq_ignore_ascii_case(&b's') {
            if let Some((season, end)) = digits(i + 1, 2) {
                if end < b.len() && b[end].eq_ignore_ascii_case(&b'e') {
                    if let Some((ep, after)) = digits(end + 1, 3) {
                        if after == b.len()
                            || !b[after].is_ascii_alphanumeric()
                            || b[after].eq_ignore_ascii_case(&b'e')
                        {
                            return (Some(season), Some(ep));
                        }
                    }
                } else if end == b.len() || !b[end].is_ascii_alphanumeric() {
                    return (Some(season), None);
                }
            }
        }
        if b[i].is_ascii_digit() {
            if let Some((season, end)) = digits(i, 2) {
                if end < b.len() && b[end].eq_ignore_ascii_case(&b'x') {
                    if let Some((ep, after)) = digits(end + 1, 3) {
                        if after == b.len() || !b[after].is_ascii_alphanumeric() {
                            return (Some(season), Some(ep));
                        }
                    }
                }
            }
        }
    }
    (None, None)
}

fn is_fiche_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Paramètre d'un magnet (`dn`, `xt`…), décodé.
fn magnet_param(magnet: &str, name: &str) -> Option<String> {
    let query = magnet.strip_prefix("magnet:?")?;
    form_urlencoded::parse(query.as_bytes())
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.into_owned())
}

/// Empreinte BitTorrent (v1) d'un magnet, en hexadécimal minuscule.
pub fn infohash(magnet: &str) -> Option<String> {
    let query = magnet.strip_prefix("magnet:?")?;
    form_urlencoded::parse(query.as_bytes())
        .filter(|(k, _)| k == "xt")
        .find_map(|(_, v)| {
            let h = v.strip_prefix("urn:btih:")?.to_owned();
            if h.len() == 40 && h.bytes().all(|b| b.is_ascii_hexdigit()) {
                Some(h.to_ascii_lowercase())
            } else if h.len() == 32 {
                base32_to_hex(&h)
            } else {
                None
            }
        })
}

fn base32_to_hex(text: &str) -> Option<String> {
    let mut bits: u64 = 0;
    let mut count = 0;
    let mut out = Vec::with_capacity(20);
    for c in text.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a',
            b'2'..=b'7' => c - b'2' + 26,
            _ => return None,
        };
        bits = (bits << 5) | u64::from(v);
        count += 5;
        if count >= 8 {
            count -= 8;
            out.push((bits >> count) as u8);
            bits &= (1 << count) - 1;
        }
    }
    (out.len() == 20).then(|| hex::encode(out))
}

/// Une année à la fin de la recherche (« Dune 2021 ») : on la retire des
/// mots cherchés, elle sert de filtre (les fiches sans année restent).
fn split_year(query: &str) -> (String, Option<u16>) {
    let trimmed = query.trim();
    if let Some((head, tail)) = trimmed.rsplit_once(' ') {
        let tail = tail.trim_matches(|c| c == '(' || c == ')');
        if let Ok(y) = tail.parse::<u16>() {
            if (1900..=2100).contains(&y) && !head.trim().is_empty() {
                return (head.trim().to_owned(), Some(y));
            }
        }
    }
    (trimmed.to_owned(), None)
}

impl Search {
    pub fn from_params(params: &HashMap<String, String>, mode: Mode) -> Self {
        let num = |k: &str| params.get(k).and_then(|v| v.trim().parse::<u32>().ok());
        let cats: Vec<u32> = params
            .get("cat")
            .map(|c| c.split(',').filter_map(|v| v.trim().parse().ok()).collect())
            .unwrap_or_default();
        Self {
            mode,
            query: params.get("q").cloned().unwrap_or_default(),
            cats,
            season: num("season").and_then(|v| u16::try_from(v).ok()),
            episode: num("ep").and_then(|v| u16::try_from(v).ok()),
            offset: num("offset").unwrap_or(0),
            limit: num("limit").unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT),
        }
    }

    /// Catégories Veldra visées : celles de `cat`, sinon celle du mode.
    fn categories(&self) -> BTreeSet<&'static str> {
        let from_cats = veldra_cats(&self.cats);
        if !from_cats.is_empty() {
            return from_cats;
        }
        let mut set = BTreeSet::new();
        match self.mode {
            Mode::Tv => {
                set.insert("serie");
            }
            Mode::Movie => {
                set.insert("film");
            }
            Mode::Music => {
                set.insert("musique");
            }
            Mode::Book => {
                set.insert("livre");
                set.insert("document");
            }
            Mode::Search => {}
        }
        set
    }
}

/// Une fiche telle que Torznab la décrit.
pub struct Item {
    pub id: String,
    pub title: String,
    pub category: String,
    pub size: u64,
    pub published_at: u64,
    pub magnet: String,
    pub infohash: Option<String>,
    pub description: String,
    pub seeders: Option<u32>,
    pub tmdb: Option<String>,
    pub imdb: Option<String>,
    pub season: Option<u16>,
    pub episode: Option<u16>,
    /// Année de la fiche, ou années possibles lues dans le nom du torrent.
    pub years: Vec<u16>,
}

/// Années plausibles (1900–2100) écrites dans un nom de release.
pub fn years_in(name: &str) -> Vec<u16> {
    name.split(|c: char| !c.is_ascii_digit())
        .filter(|tok| tok.len() == 4)
        .filter_map(|tok| tok.parse::<u16>().ok())
        .filter(|y| (1900..=2100).contains(y))
        .collect()
}

/// Lit le titre « de release » d'une fiche : nom du torrent, sinon titre.
fn release_title(summary: &Value, body: &Value, magnet: &str) -> String {
    let from_details = body["details"]["torrent"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let from_magnet = || magnet_param(magnet, "dn").filter(|s| !s.trim().is_empty());
    from_details.or_else(from_magnet).unwrap_or_else(|| {
        let mut t = summary["title"].as_str().unwrap_or("Sans titre").to_owned();
        if let (Some(s), ep) = (
            summary["episode"]["season"].as_u64(),
            summary["episode"]["episode"].as_u64(),
        ) {
            match ep {
                Some(e) => {
                    let _ = write!(t, " S{s:02}E{e:02}");
                }
                None => {
                    let _ = write!(t, " S{s:02}");
                }
            }
        } else if let Some(y) = summary["year"].as_u64() {
            let _ = write!(t, " {y}");
        }
        if let Some(v) = summary["variant"].as_str() {
            let _ = write!(t, " {}", v.replace(" · ", " "));
        }
        t
    })
}

/// Recherche complète : catalogue local, puis les autres Veldra si besoin.
pub async fn search(s: &Search, remote: bool) -> Result<Vec<Item>, String> {
    let categories = s.categories();
    let (words, year) = if s.mode == Mode::Movie {
        split_year(&s.query)
    } else {
        (s.query.trim().to_owned(), None)
    };
    let single = (categories.len() == 1)
        .then(|| categories.iter().next().copied())
        .flatten();
    // Filtres appliqués après coup : on lit plus large.
    let filtering = s.season.is_some() || year.is_some() || categories.len() > 1;
    let want = s.limit;
    let fetch = if filtering { 96 } else { want.min(96) };
    let query = json!({
        "query": words,
        "category": single,
        "sort": "recent",
        "offset": s.offset,
        "limit": fetch,
    });
    let mut found = service("POST", "/v1/catalogue/search".into(), Some(query.clone())).await?;
    let total = found["total"].as_u64().unwrap_or(0);
    if remote && s.offset == 0 && total < u64::from(FEW) && words.chars().count() >= 2 {
        let ask = json!({ "query": words, "category": single });
        if let Ok(outcome) = crate::proxy::service_timeout(
            "POST",
            "/v1/catalogue/recherche-distante".into(),
            Some(ask),
            std::time::Duration::from_secs(30),
        )
        .await
        {
            if outcome["added"].as_u64().unwrap_or(0) > 0 {
                found = service("POST", "/v1/catalogue/search".into(), Some(query)).await?;
            }
        }
    }
    let summaries: Vec<Value> = found["items"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|it| {
            let cat = it["category"].as_str().unwrap_or("");
            categories.is_empty() || categories.contains(cat)
        })
        .collect();
    let items: Vec<Item> = details(summaries)
        .await
        .into_iter()
        .filter(|it| match year {
            // Année de la fiche, sinon celles lues dans le nom du torrent ;
            // sans année connue, on garde.
            Some(y) if !it.years.is_empty() => it.years.iter().any(|fy| fy.abs_diff(y) <= 1),
            _ => true,
        })
        .filter(|it| {
            let Some(season) = s.season else { return true };
            if it.season != Some(season) {
                return false;
            }
            match s.episode {
                Some(e) => it.episode == Some(e),
                // Recherche de saison : packs et épisodes de la saison.
                None => true,
            }
        })
        .take(want as usize)
        .collect();
    Ok(with_seeders(items).await)
}

/// Lit les fiches complètes (magnet, nom du torrent…), quelques-unes à la fois.
async fn details(summaries: Vec<Value>) -> Vec<Item> {
    let semaphore = Arc::new(tokio::sync::Semaphore::new(PARALLEL));
    let mut set = tokio::task::JoinSet::new();
    for (rank, summary) in summaries.into_iter().enumerate() {
        let semaphore = Arc::clone(&semaphore);
        set.spawn(async move {
            let _permit = semaphore.acquire_owned().await.ok()?;
            let id = summary["id"].as_str()?.to_owned();
            if !is_fiche_id(&id) {
                return None;
            }
            let detail = service("GET", format!("/v1/catalogue/fiche/{id}"), None)
                .await
                .ok()?;
            let body = fiche_body(&detail);
            let magnet = body["magnet"].as_str()?.to_owned();
            if !magnet.starts_with("magnet:?") {
                return None;
            }
            let ids = &body["external_ids"];
            let title = release_title(&summary, body, &magnet);
            let (parsed_season, parsed_episode) = parse_episode(&title);
            let years = match summary["year"].as_u64().and_then(|y| u16::try_from(y).ok()) {
                Some(y) => vec![y],
                None => years_in(&title),
            };
            let item = Item {
                id: detail["id"].as_str().unwrap_or(&id).to_owned(),
                title,
                category: summary["category"].as_str().unwrap_or("autre").to_owned(),
                size: body["size_bytes"]
                    .as_u64()
                    .or_else(|| summary["size_bytes"].as_u64())
                    .unwrap_or(0),
                published_at: body["published_at"].as_u64().unwrap_or(0),
                infohash: infohash(&magnet),
                magnet,
                description: body["description"]
                    .as_str()
                    .unwrap_or("")
                    .chars()
                    .take(500)
                    .collect(),
                seeders: (summary["origin"] == "archive").then_some(1),
                tmdb: ids["tmdb"].as_str().map(str::to_owned),
                imdb: ids["imdb"].as_str().map(str::to_owned),
                years,
                season: summary["episode"]["season"]
                    .as_u64()
                    .and_then(|v| u16::try_from(v).ok())
                    .or(parsed_season),
                episode: summary["episode"]["episode"]
                    .as_u64()
                    .and_then(|v| u16::try_from(v).ok())
                    .or(parsed_episode),
            };
            Some((rank, item))
        });
    }
    let mut out: Vec<(usize, Item)> = Vec::new();
    while let Some(done) = set.join_next().await {
        if let Ok(Some(found)) = done {
            out.push(found);
        }
    }
    out.sort_by_key(|(rank, _)| *rank);
    out.into_iter().map(|(_, item)| item).collect()
}

/// Sources vues sur le DHT par les relevés de santé du service (lecture
/// seule de sa base). Sans relevé fait par ce Veldra, le nombre reste
/// inconnu.
async fn with_seeders(mut items: Vec<Item>) -> Vec<Item> {
    let hashes: Vec<String> = items.iter().filter_map(|i| i.infohash.clone()).collect();
    if hashes.is_empty() {
        return items;
    }
    let counts = tokio::task::spawn_blocking(move || read_health(&hashes))
        .await
        .ok()
        .flatten()
        .unwrap_or_default();
    for item in &mut items {
        if let Some(n) = item.infohash.as_ref().and_then(|h| counts.get(h)) {
            item.seeders = Some(item.seeders.unwrap_or(0).max(*n));
        }
    }
    items
}

fn read_health(hashes: &[String]) -> Option<HashMap<String, u32>> {
    read_health_at(
        &veldra_core::paths::data_dir().join("catalogue.sqlite3"),
        hashes,
    )
}

/// Seuls les relevés faits par ce Veldra (`checked_at`) donnent un nombre,
/// comme dans le Torznab officiel : une ligne créée par le relevé d'un pair
/// (« vu vivant », sans nombre) a `peers = 0`, qui ferait passer un torrent
/// vivant pour mort.
fn read_health_at(path: &std::path::Path, hashes: &[String]) -> Option<HashMap<String, u32>> {
    use rusqlite::{params_from_iter, Connection, OpenFlags};
    let db = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .ok()?;
    db.busy_timeout(std::time::Duration::from_secs(2)).ok()?;
    let marks = vec!["?"; hashes.len()].join(",");
    let sql = format!(
        "SELECT hash, peers FROM torrent_health WHERE hash IN ({marks}) AND checked_at > 0"
    );
    let mut stmt = db.prepare(&sql).ok()?;
    let rows = stmt
        .query_map(params_from_iter(hashes.iter()), |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
        })
        .ok()?;
    Some(
        rows.filter_map(Result::ok)
            .map(|(h, n)| (h, u32::try_from(n.max(0)).unwrap_or(u32::MAX)))
            .collect(),
    )
}

/// Flux RSS Torznab des résultats.
pub fn feed(base: &str, key: &str, items: &[Item], offset: u32) -> String {
    let mut x = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <rss version=\"2.0\" xmlns:atom=\"http://www.w3.org/2005/Atom\" xmlns:torznab=\"http://torznab.com/schemas/2015/feed\">\n\
         <channel>\n",
    );
    let _ = writeln!(
        x,
        "<atom:link href=\"{}/torznab/api\" rel=\"self\" type=\"application/rss+xml\"/>",
        escape(base)
    );
    x.push_str("<title>Veldra Mesh</title>\n<description>Catalogue pair à pair Veldra Mesh</description>\n");
    let _ = writeln!(x, "<link>{}/</link>", escape(base));
    x.push_str("<language>fr-fr</language>\n<category>search</category>\n");
    let _ = writeln!(
        x,
        "<torznab:response offset=\"{offset}\" total=\"{}\"/>",
        items.len()
    );
    for it in items {
        let link = format!(
            "{base}/torznab/dl/{}/{}",
            it.id,
            link_signature(key, &it.id)
        );
        let cats = newznab_cats(&it.category, &it.title);
        x.push_str("<item>\n");
        let _ = writeln!(x, "  <title>{}</title>", escape(&it.title));
        let _ = writeln!(x, "  <guid isPermaLink=\"false\">veldra-{}</guid>", it.id);
        let _ = writeln!(x, "  <link>{}</link>", escape(&link));
        let _ = writeln!(x, "  <comments>{}/</comments>", escape(base));
        if it.published_at > 0 {
            let _ = writeln!(x, "  <pubDate>{}</pubDate>", rfc2822(it.published_at));
        }
        let _ = writeln!(x, "  <size>{}</size>", it.size);
        if !it.description.is_empty() {
            let _ = writeln!(
                x,
                "  <description>{}</description>",
                escape(&it.description)
            );
        }
        let _ = writeln!(
            x,
            "  <enclosure url=\"{}\" length=\"{}\" type=\"application/x-bittorrent\"/>",
            escape(&link),
            it.size
        );
        if let Some(first) = cats.first() {
            let _ = writeln!(x, "  <category>{first}</category>");
        }
        let attr = |x: &mut String, name: &str, value: &str| {
            let _ = writeln!(
                x,
                "  <torznab:attr name=\"{name}\" value=\"{}\"/>",
                escape(value)
            );
        };
        for c in &cats {
            attr(&mut x, "category", &c.to_string());
        }
        attr(&mut x, "size", &it.size.to_string());
        attr(&mut x, "magneturl", &it.magnet);
        if let Some(h) = &it.infohash {
            attr(&mut x, "infohash", h);
        }
        if let Some(n) = it.seeders {
            attr(&mut x, "seeders", &n.to_string());
            attr(&mut x, "peers", &n.to_string());
        }
        if let Some(s) = it.season {
            attr(&mut x, "season", &s.to_string());
        }
        if let Some(e) = it.episode {
            attr(&mut x, "episode", &e.to_string());
        }
        if let Some(t) = it
            .tmdb
            .as_deref()
            .filter(|t| t.bytes().all(|b| b.is_ascii_digit()))
        {
            attr(&mut x, "tmdbid", t);
        }
        if let Some(i) = it.imdb.as_deref() {
            let digits = i.trim_start_matches("tt");
            if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
                attr(&mut x, "imdb", digits);
                attr(&mut x, "imdbid", &format!("tt{digits}"));
            }
        }
        attr(&mut x, "downloadvolumefactor", "1");
        attr(&mut x, "uploadvolumefactor", "1");
        x.push_str("</item>\n");
    }
    x.push_str("</channel>\n</rss>\n");
    x
}

/// Mode Torznab d'après `t`.
pub fn mode(t: &str) -> Option<Mode> {
    match t {
        "search" => Some(Mode::Search),
        "tvsearch" | "tv-search" => Some(Mode::Tv),
        "movie" | "movie-search" => Some(Mode::Movie),
        "music" | "audio" | "music-search" | "audio-search" => Some(Mode::Music),
        "book" | "book-search" => Some(Mode::Book),
        _ => None,
    }
}

/// Fiche d'un lien de téléchargement signé, et son magnet.
pub async fn magnet_of(
    key: &str,
    id: &str,
    signature: &str,
) -> Result<String, (u16, &'static str)> {
    if !is_fiche_id(id) {
        return Err((404, "Fiche introuvable."));
    }
    if !crate::auth::same_secret(signature, &link_signature(key, id)) {
        return Err((403, "Lien invalide."));
    }
    let detail = service("GET", format!("/v1/catalogue/fiche/{id}"), None)
        .await
        .map_err(|_| (502, "Le service Veldra ne répond pas."))?;
    fiche_body(&detail)["magnet"]
        .as_str()
        .filter(|m| m.starts_with("magnet:?"))
        .map(str::to_owned)
        .ok_or((404, "Cette fiche n'a pas de magnet."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn categories() {
        assert_eq!(
            newznab_cats("film", "Dune.2021.2160p.WEB-DL"),
            vec![2000, 2045]
        );
        assert_eq!(newznab_cats("serie", "Show.S01E02.1080p"), vec![5000, 5040]);
        assert_eq!(newznab_cats("serie", "Show S01E02"), vec![5000]);
        assert_eq!(newznab_cats("jeu", ""), vec![4000, 4050]);
        assert_eq!(newznab_cats("image", ""), vec![8000]);
        let wanted: Vec<_> = veldra_cats(&[5040, 2000]).into_iter().collect();
        assert_eq!(wanted, vec!["film", "serie"]);
        assert!(veldra_cats(&[6000]).is_empty());
    }

    #[test]
    fn magnets() {
        let m = "magnet:?xt=urn:btih:ABCDEF0123456789ABCDEF0123456789ABCDEF01&dn=Night%20of%20the%20Living%20Dead&tr=udp%3A%2F%2Fx";
        assert_eq!(
            infohash(m).as_deref(),
            Some("abcdef0123456789abcdef0123456789abcdef01")
        );
        assert_eq!(
            magnet_param(m, "dn").as_deref(),
            Some("Night of the Living Dead")
        );
        // Même empreinte en base32.
        let b32 = "magnet:?xt=urn:btih:VPG66AJDIVTYTK6N54ASGRLHRGV433YB";
        assert_eq!(
            infohash(b32).as_deref(),
            Some("abcdef0123456789abcdef0123456789abcdef01")
        );
        assert_eq!(infohash("http://x"), None);
    }

    #[test]
    fn annee_en_fin_de_recherche() {
        assert_eq!(split_year("Dune 2021"), ("Dune".into(), Some(2021)));
        assert_eq!(
            split_year("Blade Runner (1982)"),
            ("Blade Runner".into(), Some(1982))
        );
        assert_eq!(split_year("1917"), ("1917".into(), None));
        assert_eq!(split_year("Apollo 13"), ("Apollo 13".into(), None));
    }

    #[test]
    fn titre_de_release() {
        let summary = json!({"title": "Breaking Bad", "episode": {"season": 1, "episode": 2}, "variant": "1080p · MULTI"});
        let body = json!({"details": {}});
        assert_eq!(
            release_title(&summary, &body, "magnet:?xt=urn:btih:x"),
            "Breaking Bad S01E02 1080p MULTI"
        );
        let body = json!({"details": {"torrent": "Breaking.Bad.S01E02.720p.WEB"}});
        assert_eq!(
            release_title(&summary, &body, ""),
            "Breaking.Bad.S01E02.720p.WEB"
        );
        let body = json!({"details": {}});
        assert_eq!(
            release_title(&summary, &body, "magnet:?xt=urn:btih:x&dn=BB.S01E02"),
            "BB.S01E02"
        );
    }

    #[test]
    fn flux_et_capacites() {
        let items = vec![Item {
            id: "0123456789abcdef0123456789abcdef".into(),
            title: "Night & Day <1080p>".into(),
            category: "film".into(),
            size: 1234,
            published_at: 1_765_053_437,
            magnet: "magnet:?xt=urn:btih:abc&dn=x".into(),
            infohash: Some("abc".into()),
            description: String::new(),
            seeders: Some(4),
            tmdb: Some("603".into()),
            imdb: Some("tt0133093".into()),
            season: None,
            episode: None,
            years: vec![1999],
        }];
        let xml = feed("http://veldra:8080", "cle-de-test-assez-longue", &items, 0);
        assert!(xml.contains("<title>Night &amp; Day &lt;1080p&gt;</title>"));
        assert!(xml.contains("name=\"magneturl\" value=\"magnet:?xt=urn:btih:abc&amp;dn=x\""));
        assert!(xml.contains("name=\"seeders\" value=\"4\""));
        assert!(xml.contains("name=\"imdb\" value=\"0133093\""));
        assert!(xml.contains("<pubDate>Sat, 06 Dec 2025 20:37:17 +0000</pubDate>"));
        assert!(
            !xml.contains("cle-de-test"),
            "la clé ne doit pas apparaître"
        );
        let caps = caps("http://veldra:8080");
        assert!(caps.contains("tv-search available=\"yes\" supportedParams=\"q,season,ep\""));
        assert!(error(100, "Clé \"API\"").contains("&quot;"));
    }

    #[test]
    fn episodes() {
        assert_eq!(parse_episode("Show.S01E02.1080p"), (Some(1), Some(2)));
        assert_eq!(parse_episode("show s3e14 x"), (Some(3), Some(14)));
        assert_eq!(parse_episode("Show.S02.Complete.720p"), (Some(2), None));
        assert_eq!(parse_episode("Show.S01E01E02"), (Some(1), Some(1)));
        assert_eq!(parse_episode("Show 1x05 HDTV"), (Some(1), Some(5)));
        assert_eq!(parse_episode("Dune.2021.2160p"), (None, None));
        assert_eq!(parse_episode("Shoes.S1.Fake"), (Some(1), None));
        assert_eq!(parse_episode("MS01E02"), (None, None));
    }

    #[test]
    fn annees_du_nom() {
        assert_eq!(years_in("Dune.2021.2160p"), vec![2021]);
        assert_eq!(years_in("1917.2019.1080p"), vec![1917, 2019]);
        assert!(years_in("Show.S01E02.1080p").is_empty());
    }

    #[test]
    fn corps_de_fiche() {
        let flat = json!({"id": "x", "magnet": "magnet:?a"});
        assert_eq!(fiche_body(&flat)["magnet"], "magnet:?a");
        let nested = json!({"id": "x", "body": {"magnet": "magnet:?b"}});
        assert_eq!(fiche_body(&nested)["magnet"], "magnet:?b");
    }

    #[test]
    fn signature_des_liens() {
        let sig = link_signature("cle", "0123456789abcdef0123456789abcdef");
        assert_eq!(sig.len(), 32);
        assert_ne!(
            sig,
            link_signature("autre", "0123456789abcdef0123456789abcdef")
        );
    }

    #[test]
    fn seeders_des_seuls_releves_faits_ici() {
        let dir = std::env::temp_dir().join(format!("veldra-web-sante-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("catalogue.sqlite3");
        let _ = std::fs::remove_file(&path);
        let db = rusqlite::Connection::open(&path).unwrap();
        db.execute_batch(
            "CREATE TABLE torrent_health (
                 hash TEXT PRIMARY KEY,
                 alive_at INTEGER NOT NULL DEFAULT 0,
                 checked_at INTEGER NOT NULL DEFAULT 0,
                 peers INTEGER NOT NULL DEFAULT 0
             );
             INSERT INTO torrent_health (hash, alive_at, checked_at, peers) VALUES
                 ('aa', 100, 100, 7), ('bb', 100, 0, 0), ('cc', 0, 100, 0);",
        )
        .unwrap();
        drop(db);
        let hashes: Vec<String> = ["aa", "bb", "cc", "dd"].map(String::from).to_vec();
        let got = read_health_at(&path, &hashes).unwrap();
        assert_eq!(got.get("aa"), Some(&7));
        assert_eq!(
            got.get("bb"),
            None,
            "vu vivant par un pair, jamais relevé ici"
        );
        assert_eq!(got.get("cc"), Some(&0), "relevé ici, aucune source");
        assert_eq!(got.get("dd"), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
