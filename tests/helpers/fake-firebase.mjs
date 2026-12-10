// An in-memory stand-in for the three Firebase SDK modules the site loads (app, firestore, auth).
// Documents live in `state.docs`, keyed by their path. Tests reach the state through
// `globalThis.fakeFirebase`, and set `failWrites` to make every write throw.
export const state = (globalThis.fakeFirebase ??= {
  docs: new Map(),
  emulator: null,
  failWrites: false,
  user: null,
  nextId: 1,
});

const join = (base, segs) => [...(base?.path ? [base.path] : []), ...segs].join('/');
const children = (path) =>
  [...state.docs.entries()].filter(([p]) => p.startsWith(`${path}/`) && !p.slice(path.length + 1).includes('/'));
const snapshot = ([path, data]) => ({ id: path.split('/').pop(), data: () => ({ ...data }) });
const write = () => {
  if (state.failWrites) throw new Error('permission denied');
};

// firebase-app
export const initializeApp = (config) => ({ config });

// firebase-firestore
export const getFirestore = (app) => ({ app });
export const connectFirestoreEmulator = (db, host, port) => {
  state.emulator = { ...state.emulator, firestore: `${host}:${port}` };
};
export const collection = (base, ...segs) => ({ path: join(base, segs) });
export const doc = (base, ...segs) => ({ path: join(base, segs) });
export const where = (field, op, value) => ({ where: [field, value] });
export const orderBy = () => ({});
export const limit = () => ({});
export const query = (c, ...constraints) => ({ path: c.path, filters: constraints.filter((x) => x.where).map((x) => x.where) });
export const serverTimestamp = () => 'server-time';
export async function getDocs(q) {
  const docs = children(q.path)
    .filter(([, data]) => (q.filters ?? []).every(([f, v]) => data[f] === v))
    .map(snapshot);
  return { docs, empty: docs.length === 0 };
}
export async function getCountFromServer(c) {
  return { data: () => ({ count: children(c.path).length }) };
}
export async function getDoc(ref) {
  return { exists: () => state.docs.has(ref.path) };
}
export async function setDoc(ref, data) {
  write();
  state.docs.set(ref.path, data);
}
export async function deleteDoc(ref) {
  write();
  state.docs.delete(ref.path);
}
export async function addDoc(c, data) {
  write();
  const path = `${c.path}/doc${state.nextId++}`;
  state.docs.set(path, data);
  return { id: path.split('/').pop() };
}

// firebase-auth
export const getAuth = () => ({
  get currentUser() {
    return state.user;
  },
});
export const connectAuthEmulator = (auth, url) => {
  state.emulator = { ...state.emulator, auth: url };
};
export async function signInAnonymously() {
  state.user = { uid: 'visitor-1' };
  return { user: state.user };
}
