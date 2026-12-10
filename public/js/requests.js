// App requests: anyone can propose an app to rewrite and vote (one vote per visitor per request).
// Requests are stored in Firestore `requests/{id}`; votes in `requests/{id}/votes/{visitorId}`.
// A scheduled job forwards requests that reach the vote threshold to the factory's tracker.
import { backend, clean, LIMITS, visitorId } from './backend.js';
import { el } from './catalog.js';

const list = document.getElementById('requests');
const form = document.getElementById('request-form');
const notice = document.getElementById('request-notice');

function show(msg, error = false) {
  notice.textContent = msg;
  notice.className = `notice${error ? ' error' : ''}`;
  notice.hidden = false;
}

async function render() {
  const { fs, db } = await backend();
  const uid = await visitorId();
  const snap = await fs.getDocs(fs.query(fs.collection(db, 'requests'), fs.orderBy('createdAt', 'desc'), fs.limit(100)));
  const rows = await Promise.all(
    snap.docs.map(async (d) => {
      const votes = fs.collection(db, 'requests', d.id, 'votes');
      const [count, mine] = await Promise.all([
        fs.getCountFromServer(votes),
        fs.getDoc(fs.doc(votes, uid)),
      ]);
      return { id: d.id, ...d.data(), votes: count.data().count, voted: mine.exists() };
    }),
  );
  rows.sort((a, b) => b.votes - a.votes);
  if (!rows.length) {
    list.replaceChildren(el('p', { class: 'empty' }, 'No requests yet. Be the first.'));
    return;
  }
  list.replaceChildren(...rows.map((r) => row(r, uid)));
}

function row(r, uid) {
  const button = el('button', { class: `btn${r.voted ? ' voted' : ''}`, 'aria-pressed': String(r.voted) }, r.voted ? 'Voted' : 'Vote');
  button.addEventListener('click', async () => {
    button.disabled = true;
    try {
      const { fs, db } = await backend();
      const ref = fs.doc(db, 'requests', r.id, 'votes', uid);
      if (r.voted) await fs.deleteDoc(ref);
      else await fs.setDoc(ref, { at: fs.serverTimestamp() });
    } catch (e) {
      show(`Could not save your vote: ${e.message}`, true);
      button.disabled = false;
      return;
    }
    await refresh();
  });
  return el(
    'div',
    { class: 'row' },
    el('div', { class: 'votes' }, el('span', { class: 'count' }, r.votes), button),
    el(
      'div',
      { class: 'body' },
      el('h3', {}, `Request: ${r.alternativeTo}`),
      r.platforms?.length ? el('span', { class: 'tag' }, r.platforms.join(', ')) : null,
      el('p', {}, r.why),
    ),
  );
}

form.addEventListener('submit', async (event) => {
  event.preventDefault();
  const data = new FormData(form);
  const alternativeTo = clean(data.get('alternativeTo'), LIMITS.alternativeTo);
  const why = clean(data.get('why'), LIMITS.why);
  const platforms = data.getAll('platforms').filter((p) => ['macos', 'windows', 'linux'].includes(p));
  if (alternativeTo.length < 2 || why.length < 10) {
    show('Name the app and say in a sentence why Rusty should make a light, fast app for it.', true);
    return;
  }
  const submit = form.querySelector('button[type=submit]');
  submit.disabled = true;
  try {
    const { fs, db } = await backend();
    await visitorId();
    await fs.addDoc(fs.collection(db, 'requests'), {
      alternativeTo,
      why,
      platforms,
      createdAt: fs.serverTimestamp(),
    });
  } catch (e) {
    show(`Could not send your request: ${e.message}`, true);
    submit.disabled = false;
    return;
  }
  form.reset();
  submit.disabled = false;
  show('Thanks. Your request is listed below; ask others to vote for it.');
  await refresh();
});

async function refresh() {
  try {
    await render();
  } catch (e) {
    list.replaceChildren(el('p', { class: 'notice error' }, `Could not load requests: ${e.message}`));
  }
}

refresh();
