/**
 * Mode web (veldra-web) : l'interface parle au service par HTTP, et le
 * navigateur fait ce qui revenait à l'appli de bureau.
 *
 * - Chaque commande part en `POST /api/cmd/<nom>` (mêmes noms, mêmes
 *   arguments que les commandes Tauri). Une erreur arrive comme dans
 *   l'appli : le texte de la commande.
 * - Choisir un dossier ou un fichier « sur le PC » : ici, un dossier du
 *   serveur (fenêtre de parcours) ou un fichier envoyé depuis le navigateur.
 *   Le chemin part avec la commande (`__picked`).
 * - Un fichier « enregistré » par une commande (sauvegarde, .torrent…)
 *   arrive dans les téléchargements du navigateur.
 * - Plein écran, liens externes et relance de la fenêtre : côté navigateur.
 */
import { el } from './ui.js';
import { locale } from './i18n.js';

/** Même texte que l'appli : `api.js` réessaie alors quelques secondes. */
const SERVICE_DOWN = 'Le service Veldra redémarre…';
const WIREGUARD = 'https://www.wireguard.com/install/';

const TEXTS = {
    fr: {
        folder: 'Choisir un dossier sur le serveur',
        file: 'Choisir un fichier sur le serveur',
        up: 'Dossier parent',
        choose: 'Choisir ce dossier',
        chooseFile: 'Choisir',
        cancel: 'Annuler',
        empty: 'Dossier vide',
        expired: 'Session expirée : reconnecte-toi.',
        failed: 'Envoi du fichier impossible.',
    },
    en: {
        folder: 'Choose a folder on the server',
        file: 'Choose a file on the server',
        up: 'Parent folder',
        choose: 'Choose this folder',
        chooseFile: 'Choose',
        cancel: 'Cancel',
        empty: 'Empty folder',
        expired: 'Session expired: sign in again.',
        failed: 'Could not upload the file.',
    },
};

function text(key) {
    const lang = String(locale?.() ?? navigator.language ?? 'fr').toLowerCase().startsWith('fr') ? 'fr' : 'en';
    return TEXTS[lang][key] ?? TEXTS.fr[key];
}

const HEADERS = { 'Content-Type': 'application/json', 'X-Veldra-Web': '1' };

function loadStyles() {
    if (document.querySelector('link[data-veldra-web]')) return;
    document.head.append(el('link', { rel: 'stylesheet', href: 'css/web.css', dataset: { veldraWeb: '1' } }));
}
loadStyles();

function download(url, name) {
    const link = el('a', { href: url, download: name ?? '', rel: 'noopener' });
    document.body.append(link);
    link.click();
    link.remove();
}

async function post(command, args) {
    let response;
    try {
        response = await fetch(`/api/cmd/${encodeURIComponent(command)}`, {
            method: 'POST',
            credentials: 'same-origin',
            headers: HEADERS,
            body: JSON.stringify(args ?? {}),
        });
    } catch {
        // veldra-web redémarre : l'interface patiente puis réessaie.
        throw SERVICE_DOWN;
    }
    if (response.status === 401) {
        location.href = '/web/login';
        throw text('expired');
    }
    if (response.status === 502 || response.status === 503 || response.status === 504) throw SERVICE_DOWN;
    const body = await response.json().catch(() => null);
    if (!response.ok) throw body?.error ?? `Erreur ${response.status}`;
    for (const file of body?.downloads ?? []) download(file.url, file.name);
    return body?.ok ?? null;
}

// ── Évènements (plein écran) ────────────────────────────────────────────

const listeners = new Map();

function emit(name, payload) {
    listeners.get(name)?.forEach((handler) => {
        try { handler(payload); } catch (err) { console.error(err); }
    });
}

document.addEventListener('fullscreenchange', () => emit('plein-ecran', Boolean(document.fullscreenElement)));

async function fullscreen(on) {
    try {
        if (on && !document.fullscreenElement) await document.documentElement.requestFullscreen();
        if (!on && document.fullscreenElement) await document.exitFullscreen();
    } catch {
        // Refusé par le navigateur (pas de geste de l'utilisateur) : tant pis.
    }
}

// ── Choix d'un fichier ou d'un dossier ──────────────────────────────────

/** Fichier envoyé depuis l'ordinateur de l'utilisateur : chemin sur le serveur. */
function uploadFile(accept) {
    return new Promise((resolve, reject) => {
        const input = el('input', { type: 'file', accept, hidden: true });
        let settled = false;
        const finish = (value, error) => {
            if (settled) return;
            settled = true;
            input.remove();
            if (error !== undefined) reject(error); else resolve(value);
        };
        input.addEventListener('cancel', () => finish(null));
        input.addEventListener('change', async () => {
            const file = input.files?.[0];
            if (!file) { finish(null); return; }
            try {
                const response = await fetch(`/web/upload?name=${encodeURIComponent(file.name)}`, {
                    method: 'POST',
                    credentials: 'same-origin',
                    headers: { 'X-Veldra-Web': '1', 'Content-Type': 'application/octet-stream' },
                    body: file,
                });
                const body = await response.json().catch(() => null);
                if (!response.ok) throw body?.error ?? text('failed');
                finish(body.path);
            } catch (err) {
                finish(null, typeof err === 'string' ? err : text('failed'));
            }
        });
        document.body.append(input);
        input.click();
    });
}

async function listDir(path, withFiles) {
    const query = new URLSearchParams({ files: withFiles ? '1' : '0' });
    if (path) query.set('path', path);
    const response = await fetch(`/web/fs?${query}`, { credentials: 'same-origin' });
    const body = await response.json().catch(() => null);
    if (response.status === 401) { location.href = '/web/login'; throw text('expired'); }
    if (!response.ok) throw body?.error ?? `Erreur ${response.status}`;
    return body;
}

/** Fenêtre de parcours des dossiers du serveur. */
function browse(kind) {
    const withFiles = kind === 'file';
    return new Promise((resolve) => {
        let current = null;
        let selected = null;
        const title = el('h2', { class: 'modal__title', text: text(withFiles ? 'file' : 'folder') });
        const where = el('div', { class: 'web-picker__path' });
        const list = el('ul', { class: 'web-picker__list', role: 'listbox' });
        const error = el('p', { class: 'web-picker__error', hidden: true });
        const roots = el('div', { class: 'web-picker__roots' });
        const upButton = el('button', { class: 'btn btn--ghost btn--sm', type: 'button', text: `↑ ${text('up')}` });
        const choose = el('button', { class: 'btn btn--primary', type: 'button', text: text(withFiles ? 'chooseFile' : 'choose') });
        const cancel = el('button', { class: 'btn btn--ghost', type: 'button', text: text('cancel') });
        const dialog = el('dialog', { class: 'modal modal--wide web-picker' },
            el('div', { class: 'modal__head' }, title),
            el('div', { class: 'modal__body' }, roots, el('div', { class: 'web-picker__bar' }, upButton, where), list, error),
            el('div', { class: 'modal__foot' }, cancel, choose));

        const close = (value) => {
            dialog.close();
            dialog.remove();
            resolve(value);
        };

        const render = (listing) => {
            current = listing.path;
            selected = null;
            where.textContent = listing.path;
            upButton.disabled = !listing.parent;
            upButton.onclick = () => listing.parent && open(listing.parent);
            choose.disabled = withFiles;
            roots.replaceChildren(...(listing.roots.length > 1 ? listing.roots.map((root) =>
                el('button', {
                    class: `btn btn--sm ${listing.path.startsWith(root) ? 'btn--primary' : 'btn--ghost'}`,
                    type: 'button',
                    text: root,
                    onclick: () => open(root),
                })) : []));
            const join = (name) => `${listing.path.replace(/\/$/, '')}/${name}`;
            list.replaceChildren(...(listing.entries.length ? listing.entries.map((entry) => {
                const item = el('li', {
                    class: `web-picker__item${entry.dir ? ' web-picker__item--dir' : ''}`,
                    role: 'option',
                    tabindex: '0',
                    text: `${entry.dir ? '📁' : '📄'} ${entry.name}`,
                });
                const pick = () => {
                    if (entry.dir) { open(join(entry.name)); return; }
                    list.querySelectorAll('[aria-selected]').forEach((n) => n.removeAttribute('aria-selected'));
                    item.setAttribute('aria-selected', 'true');
                    selected = join(entry.name);
                    choose.disabled = false;
                };
                item.addEventListener('click', pick);
                item.addEventListener('dblclick', () => { if (!entry.dir) close(join(entry.name)); });
                item.addEventListener('keydown', (e) => { if (e.key === 'Enter') pick(); });
                return item;
            }) : [el('li', { class: 'web-picker__empty', text: text('empty') })]));
        };

        const open = async (path) => {
            error.hidden = true;
            try {
                render(await listDir(path, withFiles));
            } catch (err) {
                error.textContent = String(err);
                error.hidden = false;
            }
        };

        choose.addEventListener('click', () => close(withFiles ? selected : current));
        cancel.addEventListener('click', () => close(null));
        dialog.addEventListener('cancel', (e) => { e.preventDefault(); close(null); });
        document.body.append(dialog);
        dialog.showModal();
        open(null);
    });
}

/** Commandes qui ouvrent une fenêtre de choix dans l'appli de bureau. */
const PICKERS = {
    pick_folder: () => browse('folder'),
    pick_file: () => browse('file'),
    pick_torrent_file: () => uploadFile('.torrent,application/x-bittorrent'),
    backup_pick: () => uploadFile('.veldra'),
};

export const webBackend = {
    async call(command, args = {}) {
        switch (command) {
            case 'fullscreen_enter': await fullscreen(true); return null;
            case 'fullscreen_leave': await fullscreen(false); return null;
            case 'fullscreen_mode': await fullscreen(Boolean(args?.on)); return null;
            case 'app_restart': location.reload(); return null;
            case 'update_restart': return null;
            case 'open_wireguard_download': window.open(WIREGUARD, '_blank', 'noopener'); return null;
            case 'trailer_open': {
                // Ouverte tout de suite (geste de l'utilisateur), remplie ensuite.
                const tab = window.open('about:blank', '_blank');
                if (tab) tab.opener = null;
                try {
                    const reply = await post(command, args);
                    if (tab && reply?.url) tab.location.href = reply.url;
                    else tab?.close();
                } catch (err) {
                    tab?.close();
                    throw err;
                }
                return null;
            }
            default:
                break;
        }
        const picker = PICKERS[command];
        if (picker) {
            const picked = await picker();
            if (picked === null || picked === undefined) return null;
            return post(command, { ...args, __picked: picked });
        }
        return post(command, args);
    },

    /** Fichier téléchargé (lecture pendant le téléchargement, plages d'octets). */
    mediaUrl(id, index, compat = null) {
        const tail = compat ? `/compat/${encodeURIComponent(compat)}` : '';
        return `/media/${encodeURIComponent(id)}/${encodeURIComponent(index)}${tail}`;
    },

    listen(name, handler) {
        if (!listeners.has(name)) listeners.set(name, new Set());
        listeners.get(name).add(handler);
    },
};
