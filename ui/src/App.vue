<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue';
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
const review = ref<Review | null>(null);
const reviewedDetails = ref<StoredType[]>([]);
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
const eligible = computed(() => visible.value.filter(item => selected.value.includes(item.pin.digest) && item.state !== 'draft'));
const currentSummaryForDetail = computed(() => currentSummary.value);
async function openHistory(name: string, version: string) {
  await openType(name, version);
  window.setTimeout(() => document.getElementById(`history-${detail.value?.pin.digest}`)?.scrollIntoView?.(), 0);
}

function fail(cause: unknown) {
  error.value = cause instanceof Error ? cause.message : String(cause);
  if (cause instanceof TrusError && cause.code === 'SESSION_REQUIRED') {
    session.value = undefined;
    clearSession();
  }
}
async function load() {
  try {
    items.value = await api.list();
    error.value = '';
  } catch (cause) {
    fail(cause);
  }
}
function changedSelection(pin: string) {
  selected.value = selected.value.includes(pin)
    ? selected.value.filter(value => value !== pin)
    : [...selected.value, pin];
  review.value = null;
  reviewedDetails.value = [];
}
async function openType(name: string, version: string) {
  try {
    const key = { name, version };
    currentSummary.value = items.value.find(item => item.pin.key.name === name && item.pin.key.version === version) ?? null;
    detail.value = await api.show(key);
    previous.value = currentSummary.value?.previous ? await api.show(currentSummary.value.previous.key) : null;
    page.value = 'type';
    error.value = '';
  } catch (cause) {
    fail(cause);
  }
}
async function openEvidence() {
  try {
    evidence.value = [];
    for (const item of items.value.filter(value => value.state === 'locked' || value.state === 'released')) evidence.value.push(await api.show(item.pin.key));
    page.value = 'evidence';
    error.value = '';
  } catch (cause) {
    fail(cause);
  }
}
async function inspect(action: Action, keys = eligible.value.map(item => item.pin.key)) {
  try {
    const group = {
      action,
      selection: items.value
        .filter(item => keys.some(key => key.name === item.pin.key.name && key.version === item.pin.key.version))
        .map(item => ({ pin: item.pin, review_token: item.review_token })),
    };
    review.value = await api.review(group);
    reviewedDetails.value = [];
    if (action === 'lock') {
      for (const item of review.value.group.selection) reviewedDetails.value.push(await api.show(item.pin.key));
    }
    error.value = '';
  } catch (cause) {
    fail(cause);
  }
}
async function confirmReview() {
  if (!review.value || !session.value || !review.value.group.selection.length) { if (review.value?.group.selection.length && !session.value) error.value = 'Sign in to confirm'; return; }
  try {
    await api.transition(review.value.group);
    review.value = null;
    reviewedDetails.value = [];
    selected.value = [];
    await load();
  } catch (cause) {
    fail(cause);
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
      <a class="brand" href="#home" @click.prevent="page = 'home'">Trus</a>
      <nav aria-label="Main navigation">
        <button @click="page = 'home'">Home</button>
        <button @click="page = 'types'">Types</button>
        <button @click="openEvidence">Evidence</button>
        <button @click="page = 'signin'">{{ session ? session.name : 'Sign in' }}</button>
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
      :open="openHistory"
      @version="versionFilter = $event"
      @state="stateFilter = $event"
      @review="inspect($event)"
    />
    <Types v-if="page === 'types'" :items="stateFiltered" :open="openType" :state-filter="stateFilter" @state="stateFilter = $event" @review="inspect" />
    <TypePage v-if="page === 'type'" :item="detail" :summary="currentSummaryForDetail" :previous="previous" :open="openType" @review="inspect" />
    <Evidence v-if="page === 'evidence'" :items="evidence" :open="openType" />
    <SignIn v-if="page === 'signin'" :signed-in="session?.name || ''" @submit="signIn" @signout="signOut" />
    <GroupReview :review="review" :details="reviewedDetails" :confirm="confirmReview" :signed-in="Boolean(session)" />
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
