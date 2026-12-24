<script setup lang="ts">
import { computed, ref } from 'vue';
import type { Action, TypeState, TypeSummary } from './wire';
import { displayStatus, readable } from './state';
const props = defineProps<{ items: TypeSummary[]; open: (name: string, version: string) => void; stateFilter: '' | TypeState | 'ready' }>();
const emit = defineEmits<{ state: [value: '' | TypeState | 'ready']; review: [action: Action, keys: { name: string; version: string }[]] }>();
const query = ref('');
const kind = ref('');
const version = ref('');
const sort = ref<'name' | 'status'>('name');
const kinds = computed(() => [...new Set(props.items.map(item => item.kind))].sort());
const versions = computed(() => [...new Set(props.items.map(item => item.pin.key.version))].sort());
const groups = computed(() => {
  const byName = new Map<string, TypeSummary[]>();
  for (const item of props.items) byName.set(item.pin.key.name, [...(byName.get(item.pin.key.name) ?? []), item]);
  return [...byName.entries()].map(([name, rows]) => {
    const released = rows.filter(item => item.state === 'released').sort((a, b) => (b.released_order ?? 0) - (a.released_order ?? 0));
    const visible = rows.filter(item => (!version.value || item.pin.key.version === version.value)
      && (!props.stateFilter || displayStatus(item) === props.stateFilter)
      && (!kind.value || item.kind === kind.value))
      .sort((a, b) => a.pin.key.version.localeCompare(b.pin.key.version));
    return { name, rows, visible, released: released[0] };
  }).filter(group => group.visible.length && group.name.toLowerCase().includes(query.value.toLowerCase()))
    .sort((a, b) => (sort.value === 'name' ? a.name.localeCompare(b.name) : displayStatus(a.visible[0]!).localeCompare(displayStatus(b.visible[0]!)) || a.name.localeCompare(b.name)));
});
</script>
<template>
  <section>
    <h1>Types</h1>
    <div class="toolbar">
      <label>Find a type<input aria-label="Find a type" type="search" placeholder="Type name" v-model="query"></label>
      <label>Status<select aria-label="Types status filter" :value="stateFilter" @change="emit('state', ($event.target as HTMLSelectElement).value as '' | TypeState | 'ready')"><option value="">All statuses</option><option value="draft">Draft</option><option value="proposed">Proposed</option><option value="locked">Locked</option><option value="ready">Ready to release</option><option value="released">Released</option></select></label>
      <label>Kind<select aria-label="Kind filter" v-model="kind"><option value="">All kinds</option><option v-for="value in kinds" :key="value" :value="value">{{ value }}</option></select></label>
      <label>Version<select aria-label="Version filter" v-model="version"><option value="">All versions</option><option v-for="value in versions" :key="value">{{ value }}</option></select></label>
      <label>Sort<select aria-label="Sort types" v-model="sort"><option value="name">Name</option><option value="status">Status</option></select></label>
    </div>
    <table>
      <thead>
        <tr>
          <th>Name</th><th>Kind</th><th>Status</th><th>Released</th>
          <th>In progress</th><th>Passing tests</th><th>Last change</th><th>Actions</th>
        </tr>
      </thead>
      <tbody>
        <tr v-for="group in groups" :key="group.name">
          <td>{{ group.name }}</td>
          <td>{{ [...new Set(group.visible.map(item => item.kind))].join(', ') }}</td>
          <td><span v-for="item in group.visible" :key="item.pin.digest" role="status" class="status" :class="{ good: displayStatus(item) === 'ready' || item.state === 'released', bad: item.state === 'draft' }">{{ displayStatus(item) === 'ready' ? 'Ready to release' : displayStatus(item) }}</span></td>
          <td>{{ group.released?.pin.key.version ?? '—' }}</td>
          <td>
            <div v-for="item in group.visible.filter(value => value.state !== 'released')" :key="item.pin.digest">
              <button @click="open(item.pin.key.name, item.pin.key.version)">{{ item.pin.key.version }}</button>
              · {{ displayStatus(item) === 'ready' ? 'Ready to release' : displayStatus(item) }}
            </div>
            <span v-if="!group.visible.some(item => item.state !== 'released')">—</span>
          </td>
          <td>
            <div v-for="item in group.visible" :key="item.pin.digest">
              <button @click="open(item.pin.key.name, item.pin.key.version)">{{ item.pin.key.version }}</button>
              · {{ item.passing_languages.join(', ') || '—' }}
            </div>
          </td>
          <td>
            <div v-for="item in group.visible" :key="item.pin.digest">
              <button @click="open(item.pin.key.name, item.pin.key.version)">{{ item.pin.key.version }}</button>
              · {{ item.last_change ? `${item.last_change.action} by ${item.last_change.actor} at ${readable(item.last_change.at)}` : '—' }}
            </div>
          </td>
          <td class="actions">
            <template v-for="item in group.visible" :key="`actions/${item.pin.digest}`">
              <button v-if="item.state === 'proposed'" @click="emit('review', 'lock', [item.pin.key])">Lock {{ item.pin.key.version }}</button>
              <button v-if="item.state === 'locked'" @click="emit('review', 'unlock', [item.pin.key])">Unlock {{ item.pin.key.version }}</button>
              <button v-if="item.state === 'locked'" @click="emit('review', 'release', [item.pin.key])">Release {{ item.pin.key.version }}</button>
            </template>
          </td>
        </tr>
        <tr v-if="!groups.length"><td colspan="8">No types match these filters.</td></tr>
      </tbody>
    </table>
  </section>
</template>
