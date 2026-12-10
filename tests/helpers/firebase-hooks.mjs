// Module hook for tests only: the site imports the Firebase SDK from gstatic, which tests cannot
// reach. This maps those three URLs to the in-memory fake in fake-firebase.mjs.
const FAKE = new URL('./fake-firebase.mjs', import.meta.url).href;

export async function resolve(specifier, context, next) {
  if (/^https:\/\/www\.gstatic\.com\/firebasejs\/[^/]+\/firebase-(app|firestore|auth)\.js$/.test(specifier)) {
    return { url: FAKE, shortCircuit: true };
  }
  return next(specifier, context);
}
