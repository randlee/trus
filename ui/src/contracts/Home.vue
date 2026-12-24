<script setup lang="ts">
import type { Action, TypeState, TypeSummary } from './wire';
defineProps<{
  items: TypeSummary[];
  versions: string[];
  stateCounts: Record<TypeState, number>;
  readyCount: number;
  releaseSummary: { count: number; latest: number | undefined };
  selected: string[];
  versionFilter: string;
  stateFilter: '' | TypeState;
  toggle: (pin: string) => void;
  open: (name: string, version: string) => void;
}>();
const emit = defineEmits<{
  version: [value: string];
  state: [value: '' | TypeState];
  review: [action: Action];
}>();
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
          <option value="locked">Locked</option>
          <option value="released">Released</option>
        </select>
      </label>
    </div>
    <p>Ready to release: {{ readyCount }} · Released versions: {{ releaseSummary.count }} · Last release: {{ time(releaseSummary.latest) }}</p>
    <div class="toolbar">
      <span v-for="state in ['draft', 'proposed', 'locked', 'released'] as TypeState[]" :key="state" class="status">{{ state }} {{ stateCounts[state] }}</span>
    </div>
    <table>
      <thead><tr><th>Type / version</th><th>Status</th><th>Change</th><th>Before</th><th>After</th><th>Blocker</th><th>History</th><th>Select</th></tr></thead>
      <tbody>
        <tr v-for="item in items" :key="item.pin.digest">
          <td><button @click="open(item.pin.key.name, item.pin.key.version)">{{ item.pin.key.name }} · {{ item.pin.key.version }}</button></td>
          <td class="status">{{ item.state }}</td>
          <td>{{ item.change }}</td>
          <td>{{ item.before ?? '—' }}</td>
          <td>{{ item.after }}</td>
          <td class="blocker">{{ item.release_blocker?.reason ?? '—' }}</td>
          <td><a :href="`#history-${item.pin.digest}`" @click.prevent="open(item.pin.key.name, item.pin.key.version)">History</a></td>
          <td><input type="checkbox" :aria-label="`Select ${item.pin.key.name} ${item.pin.key.version}`" :checked="selected.includes(item.pin.digest)" @change="toggle(item.pin.digest)" @keydown.space.prevent="toggle(item.pin.digest)"></td>
        </tr>
      </tbody>
    </table>
    <div v-if="selected.length" class="actions">
      <button v-if="items.some(item => selected.includes(item.pin.digest) && item.state !== 'draft')" @click="emit('review', 'lock')">Review lock</button>
      <button v-if="items.some(item => selected.includes(item.pin.digest) && item.state !== 'draft')" @click="emit('review', 'unlock')">Review unlock</button>
      <button v-if="items.some(item => selected.includes(item.pin.digest) && item.state !== 'draft')" @click="emit('review', 'release')">Review release</button>
    </div>
  </section>
</template>
