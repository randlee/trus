<script setup lang="ts">
import { computed, nextTick, onMounted, ref, watch } from 'vue';
import Home from './contracts/Home.vue';
import Types from './contracts/Types.vue';
import TypePage from './contracts/Type.vue';
import Evidence from './contracts/Evidence.vue';
import SignIn from './contracts/SignIn.vue';
import GroupReview from './contracts/GroupReview.vue';
import { createClient, TrusError } from './contracts/client';
import { clearSession, displayStatus, readSession, saveSession } from './contracts/state';
import type { Action, GroupReview as Review, Omission, SessionInfo, StoredType, TypeKey, TypeState, TypeSummary } from './contracts/wire';

const api = createClient();
const page = ref<'home' | 'types' | 'type' | 'evidence' | 'signin'>('home');
const items = ref<TypeSummary[]>([]);
const detail = ref<StoredType | null>(null);
const previous = ref<StoredType | null>(null);
const currentSummary = ref<TypeSummary | null>(null);
const evidence = ref<StoredType | null>(null);
const currentView = ref<{ key: TypeKey; digest?: string }>();
const selected = ref<string[]>([]);
const snapshot = ref<{ review: Review; details: StoredType[] }>();
const session = ref<SessionInfo | undefined>(readSession());
const error = ref('');
const viewError = ref('');
const catalogueError = ref('');
const actionOutcome = ref('');
const versionFilter = ref('');
const stateFilter = ref<'' | TypeState | 'ready'>('');
const timer = ref<number | undefined>();
const catalogueLoading = ref(false);
const catalogueLoaded = ref(false);
const catalogueStale = computed(() => Boolean(catalogueError.value));
const evidenceStatus = computed(() => !currentView.value ? 'unselected' : viewError.value ? 'failed' : evidence.value ? 'ready' : catalogueError.value && !catalogueLoading.value ? 'failed' : 'loading');
const versions = computed(() => [...new Set(items.value.map(item => item.pin.key.version))].sort());
const stateFiltered = computed(() => items.value.filter(item => !stateFilter.value || displayStatus(item) === stateFilter.value));
const visible = computed(() => stateFiltered.value.filter(item => !versionFilter.value || item.pin.key.version === versionFilter.value));
const versioned = computed(() => items.value.filter(item => !versionFilter.value || item.pin.key.version === versionFilter.value));
const stateCounts = computed(() => Object.fromEntries(
  ['draft', 'proposed', 'locked', 'ready', 'released'].map(state => [state, versioned.value.filter(item => displayStatus(item) === state).length]),
) as Record<TypeState | 'ready', number>);
const releaseSummary = computed(() => {
  const released = versioned.value.filter(item => item.state === 'released');
  return [...new Set(released.map(item => item.pin.key.version))].map(version => {
    const rows = released.filter(item => item.pin.key.version === version);
    return { version, count: rows.length, latest: Math.max(...rows.map(item => item.released_at ?? 0)) };
  });
});
let generation = 0;
let catalogueGeneration = 0;
let viewReadStamp = 0;
let sessionGeneration = 0;
const transitioning = ref(false);
function invalidate(clearSelection = false) {
  generation += 1;
  snapshot.value = undefined;
  if (clearSelection) selected.value = [];
}
function navigate(target: typeof page.value) {
  viewReadStamp += 1;
  error.value = '';
  viewError.value = '';
  invalidate(target !== 'signin');
  page.value = target;
  if (target === 'home' || target === 'types') void refreshCatalogue().catch(() => {});
}
function setVersion(value: string) {
  invalidate(true);
  versionFilter.value = value;
}
function setState(value: '' | TypeState | 'ready') {
  invalidate(true);
  stateFilter.value = value;
}
function clearSelection() {
  invalidate(true);
}
function selectVisible(pins: string[]) {
  invalidate();
  selected.value = [...new Set([...selected.value, ...pins])];
}
function cancelReview() {
  if (!transitioning.value) invalidate();
}
async function openHistory(name: string, version: string) {
  await openType(name, version);
  await nextTick();
  document.getElementById(`history-${detail.value?.pin.digest}`)?.scrollIntoView?.();
}

function rejectSession(auth: number) {
  if (auth !== sessionGeneration) return false;
  sessionGeneration += 1;
  session.value = undefined;
  clearSession();
  snapshot.value = undefined;
  selected.value = [];
  return true;
}
function fail(cause: unknown, auth?: number, publish = true) {
  if (cause instanceof TrusError && cause.code === 'SESSION_REQUIRED' && auth !== undefined && !rejectSession(auth)) return;
  if (publish) error.value = cause instanceof Error ? cause.message : String(cause);
}
async function refreshCatalogue() {
  const current = ++catalogueGeneration;
  const auth = sessionGeneration;
  catalogueLoading.value = true;
  try {
    const result = await api.list();
    if (current === catalogueGeneration) {
      items.value = result;
      catalogueLoaded.value = true;
      catalogueError.value = '';
      if (error.value === 'Catalogue data is stale. Refresh before reviewing.') error.value = '';
    }
    return result;
  } catch (cause) {
    if (current === catalogueGeneration) {
      catalogueLoaded.value = true;
      catalogueError.value = cause instanceof Error ? cause.message : String(cause);
      if (cause instanceof TrusError && cause.code === 'SESSION_REQUIRED') rejectSession(auth);
    }
    throw cause;
  } finally {
    if (current === catalogueGeneration) catalogueLoading.value = false;
  }
}
function changedSelection(pin: string) {
  selected.value = selected.value.includes(pin)
    ? selected.value.filter(value => value !== pin)
    : [...selected.value, pin];
  invalidate();
}
async function openType(name: string, version: string) {
  const stamp = ++viewReadStamp;
  invalidate(true);
  viewError.value = '';
  const key = { name, version };
  currentView.value = { key, digest: items.value.find(item => item.pin.key.name === name && item.pin.key.version === version)?.pin.digest };
  detail.value = null;
  previous.value = null;
  currentSummary.value = null;
  page.value = 'type';
  try {
    const summaries = await refreshCatalogue();
    if (page.value === 'type' && stamp === viewReadStamp && summaries) await publishType(key, 'type', currentView.value?.digest, summaries, stamp);
  } catch { /* The catalogue fault is rendered by refreshCatalogue. */ }
}
async function openEvidence() {
  const stamp = ++viewReadStamp;
  const selectedType = currentView.value;
  invalidate(true);
  page.value = 'evidence';
  evidence.value = null;
  viewError.value = '';
  const key = selectedType?.key;
  const digest = selectedType?.digest;
  if (!key) return;
  try {
    const summaries = await refreshCatalogue();
    if (page.value === 'evidence' && stamp === viewReadStamp && summaries) await publishType(key, 'evidence', digest, summaries, stamp);
  } catch { /* The catalogue fault is rendered by refreshCatalogue. */ }
}
async function publishType(key: TypeKey, target: 'type' | 'evidence', digest: string | undefined, summaries: TypeSummary[], stamp: number) {
  try {
    if (page.value !== target || stamp !== viewReadStamp) return;
    const summary = summaries.find(item => item.pin.key.name === key.name && item.pin.key.version === key.version);
    if (!summary) throw new Error(`Type ${key.name} ${key.version} is no longer in the catalogue.`);
    if (digest && summary.pin.digest !== digest) throw new Error('The selected type pin changed; reopen its current version.');
    const [stored, prior] = await Promise.all([
      api.show(key),
      target === 'type' && summary.previous ? api.show(summary.previous.key) : Promise.resolve(null),
    ]);
    if (page.value !== target || stamp !== viewReadStamp) return;
    if (stored.pin.key.name !== key.name || stored.pin.key.version !== key.version || stored.pin.digest !== summary.pin.digest || stored.review_token !== summary.review_token) throw new Error('The displayed type no longer matches its current summary.');
    if (prior && (prior.pin.key.name !== summary.previous?.key.name || prior.pin.key.version !== summary.previous?.key.version)) throw new Error('The previous type response does not match its referenced version.');
    if (target === 'type') {
      currentSummary.value = summary;
      detail.value = stored;
      previous.value = prior;
    } else evidence.value = stored;
    currentView.value = { key, digest: stored.pin.digest };
    viewError.value = '';
  } catch (cause) {
    if (page.value === target && stamp === viewReadStamp) {
      viewError.value = cause instanceof Error ? cause.message : String(cause);
    }
  }
}
async function inspect(action: Action, keys?: { name: string; version: string }[]) {
  if (transitioning.value) return;
  if (catalogueStale.value) { error.value = 'Catalogue data is stale. Refresh before reviewing.'; return; }
  if (!session.value) {
    navigate('signin');
    error.value = 'Sign in to review this group';
    return;
  }
  const requested = keys
    ? keys.map(key => ({ key, pin: page.value === 'type' && detail.value?.pin.key.name === key.name && detail.value.pin.key.version === key.version
      ? detail.value.pin : items.value.find(item => item.pin.key.name === key.name && item.pin.key.version === key.version)?.pin }))
    : items.value.filter(item => selected.value.includes(item.pin.digest)).map(item => ({ key: item.pin.key, pin: item.pin }));
  const auth = sessionGeneration;
  invalidate();
  const current = generation;
  try {
    const latest = await refreshCatalogue();
    if (current !== generation || auth !== sessionGeneration || !latest) return;
    const selection: Review['group']['selection'] = [];
    const omitted: Omission[] = [];
    const rejectedPins: string[] = [];
    for (const wanted of requested) {
      const item = latest.find(value => value.pin.key.name === wanted.key.name && value.pin.key.version === wanted.key.version);
      if (!item) { omitted.push({ key: wanted.key, code: 'NOT_FOUND', reason: 'The selected type is no longer in the catalogue.' }); if (wanted.pin) rejectedPins.push(wanted.pin.digest); }
      else if (wanted.pin && item.pin.digest !== wanted.pin.digest) { omitted.push({ key: wanted.key, code: 'PIN_MISMATCH', reason: 'The selected pin changed; reopen the current version.' }); rejectedPins.push(wanted.pin.digest); }
      else selection.push({ pin: item.pin, review_token: item.review_token });
    }
    selected.value = selected.value.filter(digest => !rejectedPins.includes(digest));
    const group = { action, selection };
    const response = selection.length ? await api.review(group) : { group, omitted: [] };
    const reviewed = { ...response, omitted: [...response.omitted, ...omitted] };
    if (current !== generation || auth !== sessionGeneration) return;
    const details = await Promise.all(reviewed.group.selection.map(item => api.show(item.pin.key)));
    if (current !== generation || auth !== sessionGeneration) return;
    if (details.some((item, index) => {
      const selectedType = reviewed.group.selection[index];
      return !selectedType
        || item.pin.key.name !== selectedType.pin.key.name
        || item.pin.key.version !== selectedType.pin.key.version
        || item.pin.digest !== selectedType.pin.digest
        || item.review_token !== selectedType.review_token;
    })) throw new Error('The reviewed type snapshot no longer matches the selected group.');
    snapshot.value = { review: reviewed, details };
    error.value = '';
  } catch (cause) {
    fail(cause, auth, current === generation);
    if (current !== generation || auth !== sessionGeneration) return;
    invalidate(true);
  }
}
async function confirmReview() {
  const reviewed = snapshot.value;
  if (transitioning.value || !reviewed || !session.value || !reviewed.review.group.selection.length) return;
  const current = generation;
  const auth = sessionGeneration;
  actionOutcome.value = '';
  transitioning.value = true;
  let failure: unknown;
  try {
    await api.transition(reviewed.review.group);
  } catch (cause) {
    failure = cause;
  } finally {
    transitioning.value = false;
  }
  const superseded = generation !== current;
  if (!superseded) invalidate(true);
  const authCurrent = auth === sessionGeneration;
  if (!failure) actionOutcome.value = `${reviewed.review.group.action} succeeded.`;
  else {
    const staleSession = failure instanceof TrusError && failure.code === 'SESSION_REQUIRED' && !authCurrent;
    actionOutcome.value = `${reviewed.review.group.action} refused: ${staleSession ? 'session expired' : failure instanceof Error ? failure.message : String(failure)}`;
    fail(failure, auth, false);
  }
  const activePage = page.value;
  const active = activePage === 'type' || activePage === 'evidence' ? currentView.value : undefined;
  const affected = reviewed.review.group.selection.some(item => active && item.pin.digest === active.digest);
  const viewStamp = affected && active ? ++viewReadStamp : undefined;
  const changed = (pin: StoredType | null | undefined) => pin && reviewed.review.group.selection.some(item => item.pin.digest === pin.pin.digest);
  if (changed(detail.value)) { detail.value = null; currentSummary.value = null; previous.value = null; }
  if (changed(evidence.value)) evidence.value = null;
  const refresh = generation;
  let latest: TypeSummary[] | undefined;
  try { latest = await refreshCatalogue(); } catch { /* Keep the transition outcome separate from catalogue failure. */ }
  if (affected && active && refresh === generation && page.value === activePage && (activePage === 'type' || activePage === 'evidence')) {
    if (latest) await publishType(active.key, activePage, active.digest, latest, viewStamp!);
  }
}
async function signIn(name: string, password: string) {
  try {
    session.value = await api.signIn({ name, password });
    sessionGeneration += 1;
    saveSession(session.value);
    error.value = '';
    navigate('home');
  } catch (cause) {
    if (cause instanceof TrusError && cause.code === 'SESSION_REQUIRED') error.value = 'Name or password was not accepted.';
    else fail(cause);
  }
}
async function signOut() {
  const auth = sessionGeneration;
  try {
    await api.signOut();
    if (auth !== sessionGeneration) return;
    sessionGeneration += 1;
    session.value = undefined;
    clearSession();
    invalidate(true);
  } catch (cause) {
    fail(cause, auth);
  }
}
watch(session, value => {
  window.clearTimeout(timer.value);
  if (!value) return;
  const auth = sessionGeneration;
  timer.value = window.setTimeout(() => {
    if (auth !== sessionGeneration) return;
    sessionGeneration += 1;
    session.value = undefined;
    clearSession();
  }, Math.max(0, value.expires_at * 1000 - Date.now()));
}, { immediate: true });
onMounted(() => { void refreshCatalogue().catch(() => {}); });
</script>

<template>
  <main class="shell">
    <header>
      <a class="brand" href="#home" @click.prevent="navigate('home')">Trus</a>
      <nav aria-label="Main navigation">
        <button @click="navigate('home')">Home</button>
        <button @click="navigate('types')">Types</button>
        <button @click="openEvidence">Evidence</button>
        <button @click="navigate('signin')">{{ session ? session.name : 'Sign in' }}</button>
        <button v-if="session" @click="signOut">Sign out</button>
      </nav>
    </header>
    <p v-if="error" role="alert" class="error">{{ error }}</p>
    <p v-if="viewError && (page === 'type' || page === 'evidence')" role="alert" class="error">{{ viewError }}</p>
    <p v-if="catalogueError" role="alert" class="error">{{ catalogueError }}</p>
    <p v-if="actionOutcome" role="status">{{ actionOutcome }}</p>
    <p v-if="catalogueStale" role="status">Showing retained catalogue rows; data is stale and review is disabled.</p>
    <p v-if="catalogueLoading && (page === 'home' || page === 'types')" role="status">Loading current catalogue…</p>
    <p v-else-if="catalogueLoaded && !items.length && !error && !catalogueError && (page === 'home' || page === 'types')" role="status">No types are stored.</p>
    <Home
      v-if="page === 'home' && catalogueLoaded && items.length > 0"
      :items="visible"
      :versions="versions"
      :state-counts="stateCounts"
      :ready-count="stateCounts.ready"
      :release-summary="releaseSummary"
      :selected="selected"
      :version-filter="versionFilter"
      :state-filter="stateFilter"
      :toggle="changedSelection"
      :clear="clearSelection"
      :select-visible="selectVisible"
      :disabled="transitioning || catalogueStale"
      :open="openType"
      :history="openHistory"
      @version="setVersion"
      @state="setState"
      @review="inspect($event)"
    />
    <fieldset v-if="page === 'types' && catalogueLoaded && items.length > 0" :disabled="catalogueStale || transitioning" class="types-view">
      <Types :items="items" :open="openType" :state-filter="stateFilter" @state="setState" @review="inspect" />
    </fieldset>
    <TypePage v-if="page === 'type'" :item="detail" :summary="currentSummary" :previous="previous" :open="openType" @evidence="openEvidence" @review="inspect" />
    <Evidence v-if="page === 'evidence'" :item="evidence" :open="openType" :status="evidenceStatus" :selected="currentView" />
    <SignIn v-if="page === 'signin'" @submit="signIn" />
    <GroupReview :review="snapshot?.review ?? null" :details="snapshot?.details ?? []" :confirm="confirmReview" :cancel="cancelReview" :signed-in="Boolean(session)" :busy="transitioning" />
  </main>
</template>

<style>
* { box-sizing: border-box; }
:root { --fg: #1a1a1a; --fg2: #666; --bd: rgba(0,0,0,.1); --card: #fff; --page: #f7f7f5; --tile: rgba(0,0,0,.05); --ok: #3b6d11; --okbg: #eaf3de; --warn: #854f0b; --warnbg: #faeeda; --bad: #a32d2d; --r: 8px; --mono: ui-monospace,SFMono-Regular,Menlo,Consolas,monospace; }
body { margin: 0; background: var(--page); color: var(--fg); font: 14px/1.5 system-ui,-apple-system,"Segoe UI",sans-serif; }
.shell { max-width: 1180px; margin: 0 auto; padding: 24px 16px; }
fieldset.types-view { border: 0; margin: 0; padding: 0; min-width: 0; }
header, nav, .toolbar, .actions { display: flex; align-items: center; gap: .75rem; flex-wrap: wrap; }
header { justify-content: space-between; border-bottom: 1px solid #d1d5db; padding-bottom: 1rem; }
.brand { color: var(--fg); font-size: 1.4rem; font-weight: 700; text-decoration: none; }
button, select, input { font: inherit; }
button { cursor: pointer; border: 1px solid #9ca3af; border-radius: .3rem; padding: .35rem .7rem; background: #fff; }
button:focus-visible, input:focus-visible, select:focus-visible, a:focus-visible { outline: 3px solid #2563eb; outline-offset: 2px; }
button:disabled { cursor: not-allowed; opacity: .55; }
.panel, section section, main > section { margin: 1rem 0; padding: 14px 16px; border: .5px solid var(--bd); border-radius: 12px; background: var(--card); min-width: 0; }
.tile { background: var(--tile); border-radius: var(--r); padding: 12px; }
a { color: inherit; text-underline-offset: 2px; }
@media (prefers-color-scheme: dark) { :root { --fg: #ededed; --fg2: #9a9a9a; --bd: rgba(255,255,255,.1); --card: #1f1f1f; --page: #141414; --tile: rgba(255,255,255,.07); --ok: #97c459; --okbg: rgba(99,153,34,.16); --warn: #ef9f27; --warnbg: rgba(186,117,23,.18); --bad: #f09595; } }
table { width: 100%; border-collapse: collapse; margin-top: 1rem; }
th, td { padding: .55rem; border-bottom: 1px solid #e5e7eb; text-align: left; vertical-align: top; }
pre { overflow: auto; padding: .75rem; background: var(--tile); color: var(--fg); }
.error, .blocker, .status.bad { color: var(--bad); }
.status { display: inline-block; padding: 0 .45rem; border-radius: 999px; color: var(--warn); background: var(--warnbg); font-weight: 600; text-transform: capitalize; }
.status.good { color: var(--ok); background: var(--okbg); }
.columns { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 1rem; }
@media (max-width: 700px) { .columns { grid-template-columns: 1fr; } }
</style>
