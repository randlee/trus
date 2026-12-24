<script setup lang="ts">
import type { Action, TypeSummary } from './wire';
defineProps<{ items: TypeSummary[]; open: (name: string, version: string) => void }>();
const emit = defineEmits<{ review: [action: Action, keys: { name: string; version: string }[]] }>();
</script>
<template>
  <section>
    <h1>Types</h1>
    <table>
      <thead><tr><th>Type</th><th>Status</th><th>Released</th><th>In progress</th><th>Passing tests</th><th>Last change</th><th>Actions</th></tr></thead>
      <tbody>
        <tr v-for="item in items" :key="item.pin.digest">
          <td><button @click="open(item.pin.key.name, item.pin.key.version)">{{ item.pin.key.name }} · {{ item.pin.key.version }}</button></td>
          <td class="status">{{ item.state }}</td>
          <td>{{ item.state === 'released' ? 'Yes' : 'No' }}</td>
          <td>{{ item.state === 'draft' || item.state === 'proposed' ? 'Yes' : 'No' }}</td>
          <td>{{ item.passing_languages.join(', ') || '—' }}</td>
          <td>{{ item.last_change ? `${item.last_change.action} · ${item.last_change.actor} · ${item.last_change.at}` : '—' }}</td>
          <td class="actions" v-if="item.state !== 'draft'">
            <button v-if="item.state === 'proposed'" @click="emit('review', 'lock', [item.pin.key])">Lock</button>
            <button v-if="item.state === 'locked'" @click="emit('review', 'unlock', [item.pin.key])">Unlock</button>
            <button v-if="item.state === 'locked'" @click="emit('review', 'release', [item.pin.key])">Release</button>
          </td>
          <td v-else>Draft has no lock or release action</td>
        </tr>
      </tbody>
    </table>
  </section>
</template>
