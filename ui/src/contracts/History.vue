<script setup lang="ts">
import { computed, onUnmounted, ref } from 'vue';
import type { ActivityEvent, ActivityTarget, LoadHistory } from './historyWire';
const props = defineProps<{ load: LoadHistory; open: (target: ActivityTarget) => void }>();
type Row = { key: string; events: ActivityEvent[] };
const events = ref<ActivityEvent[]>([]), before = ref<string | null>(null), loading = ref(false), error = ref('');
const visible = ref<Record<string, number>>({});
let generation = 0, retryCursor: string | undefined;
const day = (event: ActivityEvent) => new Date(event.at * 1000).toISOString().slice(0, 10);
const actorKey = (event: ActivityEvent) => event.actor ? `actor:${event.actor.attribution}:${event.actor.name}` : event.repository ? `repo:${event.repository}` : 'actor:unknown';
const rows = computed<Row[]>(() => {
  const result: Row[] = [];
  for (let index = 0; index < events.value.length;) {
    const event = events.value[index]!;
    if (event.action !== 'add' || event.targets.length !== 1) { result.push({ key: event.id, events: [event] }); index++; continue; }
    const key = `${actorKey(event)}:${day(event)}`, grouped = [event];
    while (events.value[index + grouped.length]?.action === 'add' && events.value[index + grouped.length]?.targets.length === 1 &&
      `${actorKey(events.value[index + grouped.length]!)}:${day(events.value[index + grouped.length]!)}` === key) grouped.push(events.value[index + grouped.length]!);
    result.push({ key: grouped[0]!.id, events: grouped }); index += grouped.length;
  }
  return result;
});
const time = (at: number) => new Date(at * 1000).toLocaleString('en-US', { timeZone: 'UTC', timeZoneName: 'short' });
const who = (event: ActivityEvent) => event.actor?.name ?? 'Actor not recorded';
const targets = (row: Row) => row.events.flatMap(event => event.targets);
async function read(cursor?: string) {
  const request = ++generation, append = cursor !== undefined;
  loading.value = true; error.value = '';
  try {
    const page = await props.load(cursor, 50);
    if (request !== generation) return;
    events.value = append ? [...events.value, ...page.events] : page.events;
    before.value = page.next_before;
    retryCursor = undefined;
  } catch (cause) {
    if (request === generation) { retryCursor = cursor; error.value = cause instanceof Error ? cause.message : String(cause); }
  } finally { if (request === generation) loading.value = false; }
}
function retry() { void read(retryCursor); }
function more(row: Row) { visible.value = { ...visible.value, [row.key]: (visible.value[row.key] ?? 5) + 10 }; }
void read();
onUnmounted(() => { generation++; });
</script>
<template>
  <section class="page-content history-page" aria-labelledby="history-title">
    <h1 id="history-title">History</h1>
    <p v-if="loading && !events.length" role="status">Loading activity…</p>
    <p v-if="error" role="alert">History unavailable: {{ error }} <button type="button" @click="retry">Retry</button></p>
    <p v-if="!loading && !error && !events.length">Activity is recorded from when History is enabled. Older activity is not available.</p>
    <ol v-if="rows.length" class="history-list">
      <li v-for="row in rows" :key="row.key" class="history-row">
        <article>
          <h2 v-if="row.events.length > 1">{{ row.events.length }} additions</h2>
          <h2 v-else>{{ row.events[0]!.action.replaceAll('_', ' ') }}<span v-if="row.events[0]!.outcome"> · {{ row.events[0]!.outcome }}</span></h2>
          <p>{{ time(row.events[0]!.at) }} · {{ who(row.events[0]!) }}<span v-if="row.events[0]!.actor"> · {{ row.events[0]!.actor!.attribution }} attribution</span></p>
          <p v-if="row.events[0]!.repository">Repository: {{ row.events[0]!.repository }}</p>
          <details v-if="targets(row).length">
            <summary>{{ row.events.length > 1 ? 'Show added types' : `${targets(row).length} ${targets(row).length === 1 ? 'type' : 'types'}` }}</summary>
            <ul>
              <li v-for="(target, index) in targets(row).slice(0, visible[row.key] ?? 5)" :key="`${target.key.name}/${target.key.version}/${target.digest ?? ''}/${index}`">
                <a v-if="target.available && target.digest" href="#" @click.prevent="props.open(target)">{{ target.key.name }} · {{ target.key.version }}</a>
                <span v-else>{{ target.key.name }} · {{ target.key.version }} · unavailable</span>
              </li>
            </ul>
            <button v-if="targets(row).length > (visible[row.key] ?? 5)" type="button" @click="more(row)">Show more</button>
          </details>
        </article>
      </li>
    </ol>
    <button v-if="before && !error" type="button" :disabled="loading" @click="read(before ?? undefined)">{{ loading ? 'Loading…' : 'Load more' }}</button>
  </section>
</template>
<style scoped>
.history-page { max-width: 70rem; margin: 0 auto; padding: 1rem; }
.history-list { list-style: none; padding: 0; }
.history-row { border-bottom: 1px solid var(--bd); padding: .75rem 0; }
.history-row h2 { font-size: 1rem; margin: 0; text-transform: capitalize; }
.history-row p { margin: .25rem 0; color: var(--fg2); }
.history-row ul { padding-inline-start: 1.25rem; }
summary, button, a { cursor: pointer; }
@media (max-width: 600px) { .history-page { padding: .75rem; } }
</style>
