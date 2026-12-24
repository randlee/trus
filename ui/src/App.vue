<script setup lang="ts">
import { computed, nextTick, onMounted, ref, watch } from 'vue';
import type { AppClient } from '@synaptic-canvas/runtime-ui';
import Home from './contracts/Home.vue';
import Types from './contracts/Types.vue';
import TypePage from './contracts/Type.vue';
import Evidence from './contracts/Evidence.vue';
import SignIn from './contracts/SignIn.vue';
import GroupReview from './contracts/GroupReview.vue';
import { createClient, TrusError } from './contracts/client';
import { clearSession, readSession, saveSession } from './contracts/state';
import type { Action, GroupReview as Review, GroupRequest, SessionInfo, StoredType, TypeKey, TypeState, TypeSummary } from './contracts/wire';

defineProps<{ client: AppClient }>();
const api = createClient();
const page = ref<'home' | 'types' | 'type' | 'evidence' | 'signin'>('home');
const items = ref<TypeSummary[]>([]);
const detail = ref<StoredType | null>(null);
const previous = ref<StoredType | null>(null);
const currentSummary = ref<TypeSummary | null>(null);
const evidence = ref<StoredType[]>([]);
const selected = ref<string[]>([]);
const snapshot = ref<{ review: Review; details: StoredType[] }>();
const session = ref<SessionInfo | undefined>(readSession());
const error = ref('');
const versionFilter = ref('');
const stateFilter = ref<'' | TypeState | 'ready'>('');
const timer = ref<number | undefined>();
const versions = computed(() => [...new Set(items.value.map(item => item.pin.key.version))].sort());
const stateFiltered = computed(() => items.value.filter(item => !stateFilter.value || (stateFilter.value === 'ready' ? item.state === 'locked' && !item.release_blocker : item.state === stateFilter.value)));
const visible = computed(() => stateFiltered.value.filter(item => !versionFilter.value || item.pin.key.version === versionFilter.value));
const versioned = computed(() => items.value.filter(item => !versionFilter.value || item.pin.key.version === versionFilter.value));
const stateCounts = computed(() => Object.fromEntries(
  ['draft', 'proposed', 'locked', 'ready', 'released'].map(state => [state, versioned.value.filter(item => state === 'ready' ? item.state === 'locked' && !item.release_blocker : item.state === state).length]),
) as Record<TypeState | 'ready', number>);
const readyCount = computed(() => versioned.value.filter(item => item.state === 'locked' && !item.release_blocker).length);
const releaseSummary = computed(() => {
  const released = versioned.value.filter(item => item.state === 'released');
  return [...new Set(released.map(item => item.pin.key.version))].map(version => {
    const rows = released.filter(item => item.pin.key.version === version);
    return { version, count: rows.length, latest: Math.max(...rows.map(item => item.released_at ?? 0)) };
  });
});
const currentSummaryForDetail = computed(() => currentSummary.value);
let generation = 0;
const transitioning = ref(false);
function invalidate(clearSelection = false) {
  generation += 1;
  snapshot.value = undefined;
  if (clearSelection) selected.value = [];
}
function navigate(target: typeof page.value) {
  invalidate(target !== 'signin');
  page.value = target;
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

function fail(cause: unknown) {
  error.value = cause instanceof Error ? cause.message : String(cause);
  if (cause instanceof TrusError && cause.code === 'SESSION_REQUIRED') {
    session.value = undefined;
    clearSession();
  }
}
async function load(current = generation) {
  try {
    const result = await api.list();
    if (current !== generation) return;
    items.value = result;
    error.value = '';
  } catch (cause) {
    if (current !== generation) return;
    items.value = [];
    detail.value = null;
    currentSummary.value = null;
    previous.value = null;
    evidence.value = [];
    invalidate(true);
    fail(cause);
  }
}
function changedSelection(pin: string) {
  selected.value = selected.value.includes(pin)
    ? selected.value.filter(value => value !== pin)
    : [...selected.value, pin];
  invalidate();
}
async function openType(name: string, version: string) {
  invalidate(true);
  const current = generation;
  detail.value = null;
  previous.value = null;
  currentSummary.value = null;
  try {
    const key = { name, version };
    const summaries = await api.list(version);
    const summary = summaries.find(item => item.pin.key.name === name && item.pin.key.version === version);
    if (!summary) throw new Error(`Type ${name} ${version} was not found in the current version list.`);
    const [stored, prior] = await Promise.all([
      api.show(key),
      summary.previous ? api.show(summary.previous.key) : Promise.resolve(null),
    ]);
    if (current !== generation) return;
    if (stored.pin.key.name !== name || stored.pin.key.version !== version || stored.review_token !== summary.review_token) throw new Error('The displayed type no longer matches its current summary.');
    if (prior && (prior.pin.key.name !== summary.previous?.key.name || prior.pin.key.version !== summary.previous?.key.version)) throw new Error('The previous type response does not match its referenced version.');
    currentSummary.value = summary;
    detail.value = stored;
    previous.value = prior;
    page.value = 'type';
    error.value = '';
  } catch (cause) {
    if (current !== generation) return;
    currentSummary.value = null;
    detail.value = null;
    previous.value = null;
    fail(cause);
  }
}
async function openEvidence() {
  navigate('evidence');
  try {
    evidence.value = [];
    for (const item of items.value.filter(value => value.state === 'locked' || value.state === 'released')) evidence.value.push(await api.show(item.pin.key));
    error.value = '';
  } catch (cause) {
    evidence.value = [];
    fail(cause);
  }
}
async function inspect(action: Action, keys?: { name: string; version: string }[]) {
  if (transitioning.value) return;
  if (!session.value) {
    navigate('signin');
    error.value = 'Sign in to review this group';
    return;
  }
  invalidate();
  const current = generation;
  const wanted = keys ?? items.value.filter(item => selected.value.includes(item.pin.digest)).map(item => item.pin.key);
  try {
    const group = {
      action,
      selection: items.value
        .filter(item => wanted.some(key => key.name === item.pin.key.name && key.version === item.pin.key.version))
        .map(item => ({ pin: item.pin, review_token: item.review_token })),
    };
    const reviewed = await api.review(group);
    const details = await Promise.all(reviewed.group.selection.map(item => api.show(item.pin.key)));
    if (current !== generation) return;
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
    if (current !== generation) return;
    invalidate(true);
    fail(cause);
  }
}
async function confirmReview() {
  const reviewed = snapshot.value;
  if (transitioning.value || !reviewed || !session.value || !reviewed.review.group.selection.length) return;
  const current = generation;
  const active = page.value === 'type' ? detail.value?.pin.key : null;
  transitioning.value = true;
  try {
    await api.transition(reviewed.review.group);
    if (current === generation) {
      invalidate(true);
      const refresh = generation;
      await load(refresh);
      if (refresh === generation && active && page.value === 'type') await openType(active.name, active.version);
    } else await load(generation);
  } catch (cause) {
    if (current === generation) invalidate(true);
    await load();
    fail(cause);
  } finally {
    transitioning.value = false;
  }
}
async function signIn(name: string, password: string) {
  try {
    session.value = await api.signIn({ name, password });
    saveSession(session.value);
    page.value = 'home';
    error.value = '';
  } catch (cause) {
    fail(cause);
  }
}
async function signOut() {
  try {
    await api.signOut();
  } catch (cause) {
    fail(cause);
  } finally {
    invalidate(true);
    session.value = undefined;
    clearSession();
  }
}
watch(session, value => {
  window.clearTimeout(timer.value);
  if (!value) return;
  timer.value = window.setTimeout(() => {
    session.value = undefined;
    clearSession();
  }, Math.max(0, value.expires_at * 1000 - Date.now()));
}, { immediate: true });
onMounted(load);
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
    <Home
      v-if="page === 'home'"
      :items="visible"
      :versions="versions"
      :state-counts="stateCounts"
      :ready-count="readyCount"
      :release-summary="releaseSummary"
      :selected="selected"
      :version-filter="versionFilter"
      :state-filter="stateFilter"
      :toggle="changedSelection"
      :clear="clearSelection"
      :select-visible="selectVisible"
      :disabled="transitioning"
      :open="openHistory"
      @version="setVersion"
      @state="setState"
      @review="inspect($event)"
    />
    <Types v-if="page === 'types'" :items="stateFiltered" :open="openType" :state-filter="stateFilter" @state="setState" @review="inspect" />
    <TypePage v-if="page === 'type'" :item="detail" :summary="currentSummaryForDetail" :previous="previous" :open="openType" @review="inspect" />
    <Evidence v-if="page === 'evidence'" :items="evidence" :open="openType" />
    <SignIn v-if="page === 'signin'" :signed-in="session?.name || ''" @submit="signIn" @signout="signOut" />
    <GroupReview :review="snapshot?.review ?? null" :details="snapshot?.details ?? []" :confirm="confirmReview" :cancel="cancelReview" :signed-in="Boolean(session)" :busy="transitioning" />
  </main>
</template>

<style>
* { box-sizing: border-box; }
:root { --fg: #1a1a1a; --fg2: #666; --bd: rgba(0,0,0,.1); --card: #fff; --page: #f7f7f5; --tile: rgba(0,0,0,.05); --ok: #3b6d11; --okbg: #eaf3de; --warn: #854f0b; --warnbg: #faeeda; --bad: #a32d2d; --r: 8px; --mono: ui-monospace,SFMono-Regular,Menlo,Consolas,monospace; }
body { margin: 0; background: var(--page); color: var(--fg); font: 14px/1.5 system-ui,-apple-system,"Segoe UI",sans-serif; }
.shell { max-width: 1180px; margin: 0 auto; padding: 24px 16px; }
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
.error, .blocker { color: #991b1b; }
.status { text-transform: capitalize; }
.columns { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 1rem; }
@media (max-width: 700px) { .columns { grid-template-columns: 1fr; } }
</style>
