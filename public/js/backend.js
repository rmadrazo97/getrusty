// Firestore access for the public site. The Firebase web config is not committed: Firebase
// Hosting serves it at /__/firebase/init.json for the project the site is deployed to.
// Visitors sign in anonymously (no account, no personal data) so each one gets one vote.

const SDK = 'https://www.gstatic.com/firebasejs/10.14.1';

let ready;

async function load() {
  const res = await fetch('/__/firebase/init.json');
  if (!res.ok) throw new Error('Firebase config not found (is this served by Firebase Hosting?)');
  const config = await res.json();
  const [{ initializeApp }, fs, auth] = await Promise.all([
    import(`${SDK}/firebase-app.js`),
    import(`${SDK}/firebase-firestore.js`),
    import(`${SDK}/firebase-auth.js`),
  ]);
  const app = initializeApp(config);
  const db = fs.getFirestore(app);
  const authInstance = auth.getAuth(app);
  // Local development: `firebase emulators:start` serves the site on localhost.
  if (['localhost', '127.0.0.1'].includes(location.hostname)) {
    fs.connectFirestoreEmulator(db, '127.0.0.1', 8080);
    auth.connectAuthEmulator(authInstance, 'http://127.0.0.1:9099', { disableWarnings: true });
  }
  return { fs, db, auth, authInstance };
}

export function backend() {
  if (!ready) ready = load();
  return ready;
}

/** The visitor's anonymous user id, signing in on first use. */
export async function visitorId() {
  const { auth, authInstance } = await backend();
  if (authInstance.currentUser) return authInstance.currentUser.uid;
  const cred = await auth.signInAnonymously(authInstance);
  return cred.user.uid;
}

export const LIMITS = {
  name: 80,
  alternativeTo: 80,
  why: 1000,
  title: 120,
  details: 2000,
  version: 40,
  os: 40,
};

/** Trims a form value and enforces the same limits the security rules enforce. */
export function clean(value, max) {
  return String(value ?? '').trim().slice(0, max);
}
