<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import type { Action, TypeState, TypeSummary } from './wire';
import { displayStatus } from './state';
const props = defineProps<{
  items: TypeSummary[];
  versions: string[];
  stateCounts: Record<TypeState | 'ready', number>;
  readyCount: number;
  releaseSummary: { version: string; count: number; latest: number }[];
  selected: string[];
  clear?: () => void;
  selectVisible?: (pins: string[]) => void;
  disabled?: boolean;
  versionFilter: string;
  stateFilter: '' | TypeState | 'ready';
  toggle: (pin: string) => void;
  open: (name: string, version: string) => void;
  history: (name: string, version: string) => void;
}>();
const emit = defineEmits<{
  version: [value: string];
  state: [value: '' | TypeState | 'ready'];
  review: [action: Action];
}>();
const query = ref('');
const kind = ref('');
watch([query, kind], () => props.clear?.());
const items = computed(() => props.items
  .filter(item => item.pin.key.name.toLowerCase().includes(query.value.toLowerCase()) && (!kind.value || item.kind === kind.value))
  .sort((a, b) => a.pin.key.name.localeCompare(b.pin.key.name) || a.pin.key.version.localeCompare(b.pin.key.version)));
const selectedItems = computed(() => items.value.filter(item => props.selected.includes(item.pin.digest)));
const visiblePins = computed(() => items.value.map(item => item.pin.digest));
const hasSelected = (state: TypeState) => selectedItems.value.some(item => item.state === state);
function time(at: number | undefined) {
  return at ? new Date(at * 1000).toLocaleString('en-US', { timeZone: 'UTC', timeZoneName: 'short' }) : 'No release yet';
}
</script>
<template>
  <section>
    <h1>Type release history</h1>
    <div class="toolbar">
      <label>Version
        <select aria-label="Version filter" :value="versionFilter" @change="emit('version', ($event.target as HTMLSelectElement).value)">
          <option value="">All versions</option>
          <option v-for="version in versions" :key="version" :value="version">{{ version }}</option>
        </select>
      </label>
      <label>Status
        <select aria-label="Status filter" :value="stateFilter" @change="emit('state', ($event.target as HTMLSelectElement).value as '' | TypeState)">
          <option value="">All statuses</option>
          <option value="draft">Draft</option>
          <option value="proposed">Proposed</option>
          <option value="ready">Ready to release</option>
          <option value="locked">Locked</option>
          <option value="released">Released</option>
        </select>
      </label>
      <label>Find a type<input aria-label="Find a type" type="search" placeholder="Type name" v-model="query"></label>
      <label>Kind<select aria-label="Kind filter" v-model="kind"><option value="">All kinds</option><option v-for="value in [...new Set(props.items.map(item => item.kind))].sort()" :key="value" :value="value">{{ value }}</option></select></label>
    </div>
    <p>Ready to release: {{ readyCount }}</p>
    <table aria-label="Released versions">
      <thead><tr><th>Released version</th><th>Types released</th><th>Last release</th></tr></thead>
      <tbody><tr v-for="release in releaseSummary" :key="release.version"><td>{{ release.version }}</td><td>{{ release.count }}</td><td>{{ time(release.latest) }}</td></tr></tbody>
    </table>
    <div class="toolbar">
      <span v-for="state in ['draft', 'proposed', 'locked', 'ready', 'released'] as (TypeState | 'ready')[]" :key="state" class="status">{{ state === 'ready' ? 'Ready to release' : state }} {{ stateCounts[state] }}</span>
    </div>
    <div class="actions" aria-label="Selection actions">
      <span>{{ selected.length }} selected</span>
      <button :disabled="disabled || !items.length" @click="selectVisible?.(visiblePins)">Select visible types</button>
      <button :disabled="disabled || !selected.length" @click="clear?.()">Clear selection</button>
      <button v-if="hasSelected('proposed')" :disabled="disabled" @click="emit('review', 'lock')">Review lock</button>
      <button v-if="hasSelected('locked')" :disabled="disabled" @click="emit('review', 'unlock')">Review unlock</button>
      <button v-if="hasSelected('locked')" :disabled="disabled" @click="emit('review', 'release')">Review release</button>
    </div>
    <table>
      <thead><tr><th>Type / version</th><th>Kind</th><th>Status</th><th>Change</th><th>Before</th><th>After</th><th>Blocker</th><th>History</th><th>Select</th></tr></thead>
      <tbody>
        <tr v-for="item in items" :key="item.pin.digest">
          <td><button @click="open(item.pin.key.name, item.pin.key.version)">{{ item.pin.key.name }} · {{ item.pin.key.version }}</button></td>
          <td>{{ item.kind }}</td>
          <td class="status">{{ displayStatus(item) === 'ready' ? 'Ready to release' : displayStatus(item) }}</td>
          <td>{{ item.change }}</td>
          <td>{{ item.before ?? '—' }}</td>
          <td>{{ item.after }}</td>
          <td class="blocker">{{ item.release_blocker?.reason ?? '—' }}</td>
          <td><a :href="`#history-${item.pin.digest}`" @click.prevent="history(item.pin.key.name, item.pin.key.version)">History</a></td>
          <td><input type="checkbox" :aria-label="`Select ${item.pin.key.name} ${item.pin.key.version}`" :disabled="disabled" :checked="selected.includes(item.pin.digest)" @change="toggle(item.pin.digest)"></td>
        </tr>
        <tr v-if="!items.length"><td colspan="9">No types match these filters.</td></tr>
      </tbody>
    </table>
  </section>
</template>
