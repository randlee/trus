<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue';
import Approval, { type ApprovalRow } from './contracts/Approval.vue';
import Catalogue from './contracts/Catalogue.vue';
import SignIn from './contracts/SignIn.vue';
import TypePage from './contracts/Type.vue';
import HistoryPage from './contracts/History.vue';
import { createClient, TrusError } from './contracts/client';
import { clearSession, readSession, saveSession } from './contracts/state';
import { formatRoute, parseRoute, type Route, type TypeTab } from './contracts/routes';
import type { ActivityTarget } from './contracts/historyWire';
import type { Action, GroupReview as Review, Omission, Pin, SessionInfo, StoredType, TypeKey, TypeSummary } from './contracts/wire';
import './contracts/pages.css';

type ApprovalDraft = { action: Action; pins: Pin[] };
type CatalogueRoute = Extract<Route, { kind: 'catalogue' }>;
const buildVersion = __TRUS_VERSION__;
const blankCatalogue = (): CatalogueRoute => ({ kind: 'catalogue', tab: 'needs-you', query: '', version: '', page: 1 });
const parsed = parseRoute(window.location.hash);
const route = ref<Route>(parsed ?? blankCatalogue());
const routeError = ref(parsed || !window.location.hash ? '' : 'This address is malformed. Choose a type from the catalogue.');
const api = createClient();
const items = ref<TypeSummary[]>([]);
const selected = ref<Pin[]>([]);
const detail = ref<StoredType | null>(null);
const previous = ref<StoredType | null>(null);
const currentSummary = ref<TypeSummary | null>(null);
const currentView = ref<{ key: TypeKey; digest?: string }>();
const snapshot = ref<{ review: Review; rows: ApprovalRow[]; auth: number }>();
const acknowledged = ref(false);
const session = ref<SessionInfo | undefined>(readSession());
const error = ref(''), viewError = ref(''), catalogueError = ref(''), actionOutcome = ref('');
const catalogueLoaded = ref(false), catalogueLoading = ref(false), typeLoading = ref(false), transitioning = ref(false);
const discussionBusy = ref(false);
const timer = ref<number>();
let generation = 0, catalogueGeneration = 0, viewReadStamp = 0, sessionGeneration = 0;
let approvalReturnPins: Pin[] = [];
const catalogueStale = computed(() => Boolean(catalogueError.value));
const filters = computed(() => route.value.kind === 'catalogue' ? route.value : blankCatalogue());
const typeVersions = computed(() => {
  const current = route.value;
  return current.kind === 'type' ? [...new Set(items.value.filter(row => row.pin.key.name === current.key.name).map(row => row.pin.key.version))] : [];
});
const approvalReady = computed(() => {
  const current = snapshot.value;
  return route.value.kind === 'approval' && Boolean(session.value) && !catalogueStale.value && current?.auth === sessionGeneration &&
    current.review.group.action === route.value.action && current.rows.length === current.review.group.selection.length &&
    current.rows.every((row, index) => {
      const wanted = current.review.group.selection[index];
      return Boolean(wanted && row.current.pin.key.name === wanted.pin.key.name && row.current.pin.key.version === wanted.pin.key.version &&
        row.current.pin.digest === wanted.pin.digest && row.current.review_token === wanted.review_token && !row.priorUnavailable);
    });
});

function invalidate(clearSelection = false) {
  generation += 1;
  snapshot.value = undefined;
  acknowledged.value = false;
  if (clearSelection) selected.value = [];
}
function sameType(a: Route, b: Route) {
  return a.kind === 'type' && b.kind === 'type' && a.key.name === b.key.name && a.key.version === b.key.version && a.expectedDigest === b.expectedDigest;
}
function sameRoute(a: Route, b: Route) { return JSON.stringify(a) === JSON.stringify(b); }
function isDraft(value: unknown): value is ApprovalDraft {
  if (!value || typeof value !== 'object') return false;
  const draft = value as Partial<ApprovalDraft>;
  return ['lock', 'unlock', 'release'].includes(String(draft.action)) && Array.isArray(draft.pins) && draft.pins.length > 0 &&
    draft.pins.every(pin => Boolean(pin && typeof pin.digest === 'string' && typeof pin.key?.name === 'string' && typeof pin.key.version === 'string'));
}
function historyRoute(next: Route, replace = false, state: ApprovalDraft | null = null, load = true) {
  const old = route.value;
  routeError.value = '';
  if (sameRoute(old, next) && state === null) {
    if (next.kind === 'catalogue' && catalogueError.value && !catalogueLoading.value) retryCatalogue();
    return;
  }
  const sameTypeRoute = sameType(old, next);
  window.history[replace ? 'replaceState' : 'pushState'](state, '', formatRoute(next));
  route.value = next;
  error.value = '';
  if (sameTypeRoute) return;
  viewReadStamp += 1;
  invalidate(true);
  if (load) void enterRoute(next, old, state);
}
function catalogue(tab: CatalogueRoute['tab'] = 'needs-you') { historyRoute({ ...blankCatalogue(), tab }); }
function updateFilters(next: CatalogueRoute) {
  if (route.value.kind !== 'catalogue') return;
  routeError.value = '';
  const old = route.value;
  const queryChanged = next.query !== old.query || next.version !== old.version || next.tab !== old.tab;
  const method = next.page !== old.page || next.tab !== old.tab ? 'pushState' : 'replaceState';
  window.history[method](null, '', formatRoute(next));
  route.value = next;
  if (queryChanged) invalidate(true);
}
function searchCatalogue(query: string) {
  if (route.value.kind === 'catalogue') updateFilters({ ...route.value, query, page: 1 });
  else historyRoute({ ...blankCatalogue(), tab: 'all', query, page: 1 });
}
function setSelected(pins: Pin[]) { invalidate(); selected.value = pins; }
function rejectSession(auth: number) {
  if (auth !== sessionGeneration) return false;
  sessionGeneration += 1;
  session.value = undefined;
  clearSession();
  snapshot.value = undefined;
  acknowledged.value = false;
  selected.value = [];
  return true;
}
function fail(cause: unknown, auth?: number, publish = true) {
  if (cause instanceof TrusError && cause.code === 'SESSION_REQUIRED' && auth !== undefined && !rejectSession(auth)) return;
  if (publish) error.value = cause instanceof Error ? cause.message : String(cause);
}
async function refreshCatalogue() {
  const current = ++catalogueGeneration, auth = sessionGeneration;
  catalogueLoading.value = true;
  try {
    const result = await api.list();
    if (current === catalogueGeneration) {
      items.value = result;
      catalogueLoaded.value = true;
      if (error.value === 'Catalogue data is stale. Refresh before reviewing.') error.value = '';
      catalogueError.value = '';
    }
    return result;
  } catch (cause) {
    if (current === catalogueGeneration) {
      catalogueError.value = cause instanceof Error ? cause.message : String(cause);
      if (cause instanceof TrusError && cause.code === 'SESSION_REQUIRED') rejectSession(auth);
    }
    throw cause;
  } finally { if (current === catalogueGeneration) catalogueLoading.value = false; }
}
function retryCatalogue() { void refreshCatalogue().catch(() => {}); }
function currentType(next: Route, stamp: number) {
  return next.kind === 'type' && route.value.kind === 'type' && next.key.name === route.value.key.name &&
    next.key.version === route.value.key.version && stamp === viewReadStamp;
}
async function loadType(next: Extract<Route, { kind: 'type' }>, summaries?: TypeSummary[], stamp = ++viewReadStamp, preserve = false) {
  const key = next.key, auth = sessionGeneration;
  typeLoading.value = true;
  currentView.value = { key };
  if (!preserve) {
    detail.value = null;
    previous.value = null;
    currentSummary.value = null;
  }
  viewError.value = '';
  try {
    const latest = summaries ?? await refreshCatalogue();
    if (auth !== sessionGeneration || !currentType(next, stamp)) return;
    const summary = latest.find(row => row.pin.key.name === key.name && row.pin.key.version === key.version);
    if (!summary) {
      if (next.expectedDigest) {
        viewError.value = 'This historical pin is no longer current. Return to History to inspect the event.';
        return;
      }
      throw new Error(`Type ${key.name} ${key.version} is no longer in the catalogue.`);
    }
    if (next.expectedDigest && summary.pin.digest !== next.expectedDigest) {
      viewError.value = 'This historical pin is no longer current. Return to History to inspect the event.';
      return;
    }
    const stored = await api.show(key);
    if (auth !== sessionGeneration || !currentType(next, stamp)) return;
    if (next.expectedDigest && stored.pin.digest !== next.expectedDigest) {
      viewError.value = 'This historical pin is no longer current. Return to History to inspect the event.';
      return;
    }
    if (stored.pin.key.name !== key.name || stored.pin.key.version !== key.version || stored.pin.digest !== summary.pin.digest || stored.review_token !== summary.review_token) throw new Error('The displayed type no longer matches its current summary.');
    let prior: StoredType | null = null;
    if (summary.previous) {
      try {
        const result = await api.show(summary.previous.key);
        if (result.pin.key.name === summary.previous.key.name && result.pin.key.version === summary.previous.key.version && result.pin.digest === summary.previous.digest) prior = result;
      } catch { /* Current detail remains readable when the expected prior cannot be loaded. */ }
    }
    if (auth !== sessionGeneration || !currentType(next, stamp)) return;
    detail.value = stored;
    previous.value = prior;
    currentSummary.value = summary;
    currentView.value = { key, digest: stored.pin.digest };
    viewError.value = '';
  } catch (cause) {
    if (auth === sessionGeneration && currentType(next, stamp)) viewError.value = cause instanceof Error ? cause.message : String(cause);
  } finally { if (stamp === viewReadStamp) typeLoading.value = false; }
}
async function writeDiscussion(write: (item: StoredType) => Promise<unknown>, action: 'comment' | 'reject' | 'withdraw'): Promise<boolean> {
  const message = { comment: ['Comment added.', 'Comment'], reject: ['Type rejected.', 'Rejection'], withdraw: ['Rejection withdrawn.', 'Withdrawal'] }[action];
  const active = route.value, item = detail.value, auth = sessionGeneration, stamp = viewReadStamp;
  if (discussionBusy.value || active.kind !== 'type' || !item || !currentSummary.value || !session.value) return false;
  discussionBusy.value = true;
  error.value = '';
  actionOutcome.value = '';
  try {
    await write(item);
    if (auth !== sessionGeneration) return false;
    actionOutcome.value = `${message[0]} ${item.pin.key.name} · ${item.pin.key.version}`;
    if (currentType(active, stamp)) await loadType(active, undefined, stamp, true);
    return true;
  } catch (cause) {
    if (auth !== sessionGeneration) return false;
    const unknown = cause instanceof TrusError && ['CONNECTION', 'UNAVAILABLE'].includes(cause.code);
    actionOutcome.value = `${message[1]} for ${item.pin.key.name} · ${item.pin.key.version} ${unknown ? 'outcome unknown' : 'refused'}: ${cause instanceof Error ? cause.message : String(cause)}`;
    fail(cause, auth, false);
    return false;
  } finally {
    discussionBusy.value = false;
  }
}
function addComment(text: string) {
  return writeDiscussion(item => api.comment({ pin: item.pin, text }), 'comment');
}
function decideType(action: 'reject' | 'withdraw', reason: string) {
  return writeDiscussion(item => api.reject({ target: { pin: item.pin, review_token: item.review_token }, action, reason }),
    action);
}
const discussionWrite = { comment: addComment, decision: decideType };
async function enterRoute(next: Route, old: Route, state: unknown) {
  if (next.kind === 'catalogue') {
    if (old.kind !== 'catalogue' || !catalogueLoaded.value || catalogueStale.value) retryCatalogue();
  } else if (next.kind === 'type') await loadType(next);
  else if (next.kind === 'approval') {
    if (!isDraft(state) || state.action !== next.action) {
      historyRoute({ ...blankCatalogue(), tab: 'all' }, true);
      return;
    }
    await inspect(next.action, state.pins, false);
  }
}
function syncLocation() {
  const next = parseRoute(window.location.hash || '#/types');
  if (!next) { routeError.value = 'This address is malformed. Choose a type from the catalogue.'; return; }
  routeError.value = '';
  if (sameRoute(route.value, next)) return;
  const old = route.value;
  const sameTypeRoute = sameType(old, next);
  route.value = next;
  error.value = '';
  if (sameTypeRoute) return;
  viewReadStamp += 1;
  invalidate(next.kind !== 'catalogue');
  void enterRoute(next, old, window.history.state);
}
function openType(key: TypeKey, tab: TypeTab = 'overview') {
  historyRoute({ kind: 'type', key, tab });
}
function openByParts(name: string, version: string) { openType({ name, version }); }
function openHistoryTarget(target: ActivityTarget) {
  if (target.available && target.digest) historyRoute({ kind: 'type', key: target.key, tab: 'overview', expectedDigest: target.digest });
}
function changeTypeTab(tab: TypeTab) {
  if (route.value.kind === 'type') historyRoute({ ...route.value, tab, language: tab === 'code' ? route.value.language : undefined });
}
function changeLanguage(language: string) {
  if (route.value.kind === 'type' && route.value.tab === 'code') historyRoute({ ...route.value, language });
}
async function inspect(action: Action, keys?: TypeKey[] | Pin[], enterApproval = true) {
  if (transitioning.value) return;
  if (catalogueStale.value) { error.value = 'Catalogue data is stale. Refresh before reviewing.'; return; }
  if (!session.value) { historyRoute({ kind: 'signin' }, !enterApproval); error.value = 'Sign in to review this group'; return; }
  const requested: Pin[] = keys ? keys.map(value => 'digest' in value ? value :
    (route.value.kind === 'type' && detail.value?.pin.key.name === value.name && detail.value.pin.key.version === value.version ? detail.value.pin :
      items.value.find(row => row.pin.key.name === value.name && row.pin.key.version === value.version)?.pin)).filter((pin): pin is Pin => Boolean(pin)) : [...selected.value];
  if (!requested.length) { error.value = 'Select at least one exact type pin to review.'; return; }
  const auth = sessionGeneration;
  const fromCatalogue = route.value.kind === 'catalogue';
  invalidate();
  const current = generation;
  try {
    const latest = await refreshCatalogue();
    if (current !== generation || auth !== sessionGeneration) return;
    const selection: Review['group']['selection'] = [], omitted: Omission[] = [];
    for (const pin of requested) {
      const row = latest.find(value => value.pin.key.name === pin.key.name && value.pin.key.version === pin.key.version);
      if (!row) omitted.push({ key: pin.key, code: 'NOT_FOUND', reason: 'The selected type is no longer in the catalogue.' });
      else if (row.pin.digest !== pin.digest) omitted.push({ key: pin.key, code: 'PIN_MISMATCH', reason: 'The selected pin changed; reopen the current version.' });
      else selection.push({ pin: row.pin, review_token: row.review_token });
    }
    const group = { action, selection };
    const response = selection.length ? await api.review(group) : { group, omitted: [] };
    const review = { ...response, omitted: [...response.omitted, ...omitted] };
    if (current !== generation || auth !== sessionGeneration) return;
    const rows = await Promise.all(review.group.selection.map(async selectedType => {
      const currentType = await api.show(selectedType.pin.key);
      if (currentType.pin.digest !== selectedType.pin.digest || currentType.review_token !== selectedType.review_token) throw new Error('The reviewed type snapshot no longer matches the selected group.');
      const summary = latest.find(row => row.pin.digest === selectedType.pin.digest);
      let prior: StoredType | null = null, priorUnavailable = false;
      if (summary?.previous) {
        try {
          const result = await api.show(summary.previous.key);
          if (result.pin.key.name === summary.previous.key.name && result.pin.key.version === summary.previous.key.version && result.pin.digest === summary.previous.digest) prior = result;
          else priorUnavailable = true;
        } catch { priorUnavailable = true; }
      }
      return { current: currentType, prior, priorUnavailable };
    }));
    if (current !== generation || auth !== sessionGeneration) return;
    snapshot.value = { review, rows, auth };
    selected.value = review.group.selection.map(item => item.pin);
    acknowledged.value = false;
    error.value = '';
    if (enterApproval) {
      approvalReturnPins = fromCatalogue ? review.group.selection.map(({ pin }) => pin) : [];
      routeError.value = '';
      const next: Route = { kind: 'approval', action };
      const draft: ApprovalDraft = { action: review.group.action,
        pins: review.group.selection.map(({ pin }) => ({ key: { name: pin.key.name, version: pin.key.version }, digest: pin.digest })) };
      window.history.pushState(draft, '', formatRoute(next));
      route.value = next;
      viewReadStamp += 1;
    }
  } catch (cause) {
    const message = cause instanceof Error ? cause.message : String(cause);
    if (current === generation && message === catalogueError.value) {
      if (route.value.kind === 'type') error.value = message;
    } else fail(cause, auth, current === generation);
    if (current === generation && auth === sessionGeneration) invalidate(true);
  }
}
function cancelReview() {
  const pins = approvalReturnPins;
  approvalReturnPins = [];
  historyRoute({ ...blankCatalogue(), tab: 'all' }, true, null);
  selected.value = pins;
}
async function confirmReview() {
  const current = snapshot.value;
  if (!approvalReady.value || transitioning.value || !current) return;
  const auth = sessionGeneration, owner = generation, group = current.review.group;
  actionOutcome.value = '';
  transitioning.value = true;
  let failure: unknown;
  try { await api.transition(group); } catch (cause) { failure = cause; } finally { transitioning.value = false; }
  if (!failure) actionOutcome.value = `${group.action} succeeded.`;
  else {
    const stale = failure instanceof TrusError && failure.code === 'SESSION_REQUIRED' && auth !== sessionGeneration;
    const unknown = failure instanceof TrusError && ['CONNECTION', 'UNAVAILABLE'].includes(failure.code);
    actionOutcome.value = `${group.action} ${unknown ? 'outcome unknown' : 'refused'}: ${stale ? 'session expired' : failure instanceof Error ? failure.message : String(failure)}`;
    fail(failure, auth, false);
  }
  if (!failure && generation === owner && route.value.kind === 'approval' && route.value.action === group.action) {
    historyRoute({ ...blankCatalogue(), tab: 'all' }, true, null, false);
  }
  snapshot.value = undefined;
  acknowledged.value = false;
  const active = route.value;
  const affected = active.kind === 'type' && group.selection.some(item => item.pin.key.name === active.key.name && item.pin.key.version === active.key.version);
  const stamp = affected ? ++viewReadStamp : viewReadStamp;
  if (affected) { detail.value = null; previous.value = null; currentSummary.value = null; }
  try {
    const latest = await refreshCatalogue();
    if (affected && active.kind === 'type' && route.value.kind === 'type' && sameType(active, route.value) && stamp === viewReadStamp) await loadType(active, latest, stamp);
  } catch (cause) {
    if (affected && active.kind === 'type' && route.value.kind === 'type' && sameType(active, route.value) && stamp === viewReadStamp) {
      viewError.value = cause instanceof Error ? cause.message : String(cause);
      typeLoading.value = false;
    }
  }
}
async function signIn(name: string, password: string) {
  try {
    session.value = await api.signIn({ name, password });
    sessionGeneration += 1;
    saveSession(session.value);
    catalogue();
  } catch (cause) {
    if (cause instanceof TrusError && cause.code === 'SESSION_REQUIRED') error.value = 'Name or password was not accepted.';
    else fail(cause);
  }
}
async function signOut() {
  const auth = sessionGeneration;
  try { await api.signOut(); if (auth === sessionGeneration) { rejectSession(auth); historyRoute({ kind: 'signin' }, true); } }
  catch (cause) {
    if (cause instanceof TrusError && cause.code === 'SESSION_REQUIRED') {
      if (rejectSession(auth)) historyRoute({ kind: 'signin' }, true);
    } else fail(cause, auth);
  }
}
function sessionExpired(value: SessionInfo | undefined) {
  window.clearTimeout(timer.value);
  if (!value) return;
  const auth = sessionGeneration;
  timer.value = window.setTimeout(() => {
    if (auth === sessionGeneration && rejectSession(auth)) {
      historyRoute({ kind: 'signin' }, true);
      error.value = 'Your session expired. Sign in again.';
    }
  }, Math.max(0, value.expires_at * 1000 - Date.now()));
}
watch(session, sessionExpired, { immediate: true });
onMounted(() => {
  window.addEventListener('popstate', syncLocation);
  window.addEventListener('hashchange', syncLocation);
  void enterRoute(route.value, route.value, window.history.state);
});
onUnmounted(() => {
  window.removeEventListener('popstate', syncLocation);
  window.removeEventListener('hashchange', syncLocation);
  window.clearTimeout(timer.value);
});
</script>

<template>
  <header class="app-nav"><a class="brand" href="#/types" @click.prevent="catalogue()"><span>trus</span><span class="brand__version">v{{ buildVersion }}</span></a>
    <label class="app-nav__search"><span class="sr-only">Find a type or field</span><input aria-label="Find a type or field" type="search" placeholder="Find a type or field" :value="route.kind === 'catalogue' ? route.query : ''" @input="searchCatalogue(($event.target as HTMLInputElement).value)"></label>
    <nav aria-label="Main navigation">
      <div class="app-nav__links"><button @click="catalogue('needs-you')">Needs you</button><button @click="catalogue('all')">Types</button><button v-if="currentView" @click="openType(currentView.key, 'evidence')">Evidence</button></div>
      <a href="#/history" @click.prevent="historyRoute({ kind: 'history' })">History</a>
      <span v-if="session" class="app-nav__identity">Signed in as</span><button @click="historyRoute({ kind: 'signin' })">{{ session?.name ?? 'Sign in' }}</button><button v-if="session" @click="signOut">Sign out</button>
    </nav>
  </header>
  <p v-if="routeError" role="alert">{{ routeError }}</p><p v-if="error" role="alert">{{ error }}</p><p v-if="viewError && route.kind === 'type'" role="alert">{{ viewError }}</p><p v-if="catalogueError && route.kind !== 'type'" role="alert">{{ catalogueLoaded ? catalogueError : `Catalogue unavailable: ${catalogueError}` }}</p><p v-if="actionOutcome" role="status">{{ actionOutcome }}</p>
  <p v-if="catalogueStale && catalogueLoaded" role="status">Showing retained catalogue rows; data is stale and review is disabled.</p>
  <button v-if="route.kind === 'catalogue' && catalogueError" :disabled="catalogueLoading" @click="retryCatalogue">Retry</button>
  <p v-if="route.kind === 'catalogue' && catalogueLoading" role="status">Loading current catalogue…</p>
  <Catalogue v-if="route.kind === 'catalogue' && catalogueLoaded" :rows="items" :filters="filters" :selected="selected" :stale="catalogueStale" @filters="updateFilters" @selected="setSelected" @open="openType" @review="inspect($event)" />
  <main v-else-if="route.kind === 'catalogue'" class="page-content"><h1>Types</h1></main>
  <main v-else-if="route.kind === 'type'" class="page-content">
    <h1 v-if="!detail">{{ route.key.name }} · {{ route.key.version }}</h1><p v-if="typeLoading && !detail" role="status">Loading type…</p>
    <TypePage v-if="detail && currentSummary" :item="detail" :summary="currentSummary" :previous="previous" :open="openByParts" :tab="route.tab" :language="route.language" :versions="typeVersions" :session="session" :discussion-busy="discussionBusy" :discussion-write="discussionWrite" @tab="changeTypeTab" @language="changeLanguage" @review="inspect" />
  </main>
  <HistoryPage v-else-if="route.kind === 'history'" :load="api.loadHistory" :open="openHistoryTarget" />
  <Approval v-else-if="route.kind === 'approval'" :review="snapshot?.review ?? null" :rows="snapshot?.rows ?? []" :acknowledged="acknowledged" :ready="approvalReady" :busy="transitioning" @acknowledgement="acknowledged = $event" @confirm="confirmReview" @cancel="cancelReview" />
  <main v-else class="page-content"><SignIn @submit="signIn" /></main>
</template>

<style>
* { box-sizing: border-box; }
:root { color-scheme: light dark; --fg: #16202e; --fg2: #5b6675; --bd: #dfe3e9; --card: #fff; --page: #f6f7f9; --tile: #e8eefd; --accent: #1f4fd8; --accent-bg: #e8eefd; --on-accent: #fff; --ok: #14713d; --okbg: #e2f4e9; --warn: #8a5300; --warnbg: #fdf0d9; --bad: #b3261e; --badbg: #fce8e6; --r: 8px; --mono: ui-monospace,SFMono-Regular,Menlo,Consolas,monospace; }
body { margin: 0; background: var(--page); color: var(--fg); font: 14px/1.5 system-ui,-apple-system,"Segoe UI",sans-serif; }
.brand { display: inline-flex; align-items: baseline; gap: .35rem; }
.brand__version { color: var(--fg2, #5b6675); font-size: .75rem; font-weight: 500; white-space: nowrap; }
a { color: inherit; text-underline-offset: 2px; }
pre { overflow: auto; padding: .75rem; background: var(--tile); color: var(--fg); }
.error, .blocker, .status.bad { color: var(--bad); }
.status { display: inline-block; padding: 0 .45rem; border-radius: 999px; color: var(--warn); background: var(--warnbg); font-weight: 600; text-transform: capitalize; }
.status.good { color: var(--ok); background: var(--okbg); }
@media (prefers-color-scheme: dark) { :root { --fg: #e8ecf2; --fg2: #9aa6b6; --bd: #2c3441; --card: #1a1f28; --page: #12151b; --tile: #1f2c4d; --accent: #8fb0ff; --accent-bg: #1f2c4d; --on-accent: #0d1530; --ok: #6fd39b; --okbg: #16341f; --warn: #f1bd68; --warnbg: #3a2b12; --bad: #ff9c94; --badbg: #43201d; } }
</style>
