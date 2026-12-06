// Connexion à veldra-web : envoie le mot de passe, puis ouvre l'interface.

const english = !navigator.language?.toLowerCase().startsWith('fr');
if (english) {
    document.documentElement.lang = 'en';
    document.querySelectorAll('[data-en]').forEach((el) => { el.textContent = el.dataset.en; });
}

const form = document.getElementById('login-form');
const error = document.getElementById('login-error');
const button = form.querySelector('button');

function show(message) {
    error.textContent = message;
    error.hidden = !message;
}

form.addEventListener('submit', async (event) => {
    event.preventDefault();
    show('');
    button.disabled = true;
    try {
        const response = await fetch('/web/login', {
            method: 'POST',
            credentials: 'same-origin',
            headers: { 'Content-Type': 'application/json', 'X-Veldra-Web': '1' },
            body: JSON.stringify({ password: form.password.value }),
        });
        if (response.ok) {
            location.replace('/');
            return;
        }
        const body = await response.json().catch(() => ({}));
        show(english && response.status === 401 ? 'Wrong password.' : (body.error ?? `Erreur ${response.status}`));
    } catch {
        show(english ? 'Server unreachable.' : 'Serveur injoignable.');
    } finally {
        button.disabled = false;
        form.password.select();
    }
});
