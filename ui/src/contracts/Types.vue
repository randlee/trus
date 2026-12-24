<script setup lang="ts">
import { computed } from 'vue';
import type { Action, TypeState, TypeSummary } from './wire';
const props = defineProps<{
  items: TypeSummary[];
  open: (name: string, version: string) => void;
  stateFilter: '' | TypeState | 'ready';
}>();
const emit = defineEmits<{
  state: [value: '' | TypeState | 'ready'];
  review: [action: Action, keys: { name: string; version: string }[]];
}>();
const groups = computed(() => {
  const byName = new Map<string, TypeSummary[]>();
  for (const item of props.items) byName.set(item.pin.key.name, [...(byName.get(item.pin.key.name) ?? []), item]);
  return [...byName.entries()].map(([name, rows]) => {
    const released = rows.filter(item => item.state === 'released').sort((a, b) => (b.released_order ?? 0) - (a.released_order ?? 0));
    const inProgress = rows.filter(item => item.state !== 'released').map(item => item.pin.key.version);
    return { name, rows, released: released[0], inProgress };
  });
});
function readable(at: number | undefined) {
  return at ? new Date(at * 1000).toLocaleString('en-US', { timeZone: 'UTC', timeZoneName: 'short' }) : '—';
}
</script>
<template>
  <section>
    <h1>Types</h1>
    <label>Status
      <select aria-label="Types status filter" :value="stateFilter" @change="emit('state', ($event.target as HTMLSelectElement).value as '' | TypeState | 'ready')">
        <option value="">All statuses</option>
        <option value="draft">Draft</option>
        <option value="proposed">Proposed</option>
        <option value="locked">Locked</option>
        <option value="ready">Ready to release</option>
        <option value="released">Released</option>
      </select>
    </label>
    <table>
      <thead><tr><th>Name</th><th>Status</th><th>Released</th><th>In progress</th><th>Passing tests</th><th>Last change</th><th>Actions</th></tr></thead>
      <tbody>
        <tr v-for="group in groups" :key="group.name">
          <td>
            <button v-for="item in group.rows" :key="item.pin.digest" @click="open(item.pin.key.name, item.pin.key.version)">{{ item.pin.key.version }}</button>
            <strong>{{ group.name }}</strong>
          </td>
          <td>{{ group.rows.map(item => item.state).join(', ') }}</td>
          <td>{{ group.released?.pin.key.version ?? '—' }}</td>
          <td>{{ group.inProgress.join(', ') || '—' }}</td>
          <td>{{ [...new Set(group.rows.flatMap(item => item.passing_languages))].join(', ') || '—' }}</td>
          <td>{{ group.rows.map(item => item.last_change ? `${item.last_change.action} by ${item.last_change.actor} at ${readable(item.last_change.at)}` : '').filter(Boolean).join('; ') || '—' }}</td>
          <td class="actions">
            <template v-for="item in group.rows" :key="`actions/${item.pin.digest}`">
              <button v-if="item.state === 'proposed'" @click="emit('review', 'lock', [item.pin.key])">Lock {{ item.pin.key.version }}</button>
              <button v-if="item.state === 'locked'" @click="emit('review', 'unlock', [item.pin.key])">Unlock {{ item.pin.key.version }}</button>
              <button v-if="item.state === 'locked'" @click="emit('review', 'release', [item.pin.key])">Release {{ item.pin.key.version }}</button>
            </template>
          </td>
        </tr>
      </tbody>
    </table>
  </section>
</template>
