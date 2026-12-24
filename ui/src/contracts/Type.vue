<script setup lang="ts">
import type { Action, StoredType, TypeSummary } from './wire';
defineProps<{
  item: StoredType | null;
  summary: TypeSummary | null;
  previous: StoredType | null;
  open: (name: string, version: string) => void;
}>();
const emit = defineEmits<{ review: [action: Action, keys: { name: string; version: string }[]] }>();
function readable(at: number) {
  return new Date(at * 1000).toLocaleString('en-US', { timeZone: 'UTC', timeZoneName: 'short' });
}
</script>
<template>
  <section v-if="item && summary">
    <h1>{{ item.pin.key.name }} · {{ item.pin.key.version }}</h1>
    <p>Status: <span class="status">{{ item.state }}</span> · Lock ID: {{ item.lock_id ?? 'none' }} · Evidence digest: {{ item.evidence_digest }}</p>
    <div class="actions" v-if="item.state !== 'draft'">
      <button v-if="item.state === 'proposed'" @click="emit('review', 'lock', [item.pin.key])">Lock</button>
      <button v-if="item.state === 'locked'" @click="emit('review', 'unlock', [item.pin.key])">Unlock</button>
      <button v-if="item.state === 'locked'" @click="emit('review', 'release', [item.pin.key])">Release</button>
    </div>
    <section id="changes">
      <h2>Changes</h2>
      <div class="columns"><article><h3>Before</h3><pre>{{ previous?.definition.model ?? summary.before ?? 'No previous version' }}</pre></article><article><h3>After</h3><pre>{{ item.definition.model }}</pre></article></div>
      <p>Change: {{ summary.change }}</p>
    </section>
    <section id="schema"><h2>Schema</h2><pre>{{ item.definition.schema }}</pre></section>
    <section id="renderings"><h2>Renderings</h2><article v-for="(value, language) in item.definition.renderings" :key="language"><h3>{{ language }}</h3><pre>{{ value }}</pre></article></section>
    <section id="samples"><h2>Sourced samples</h2><article v-for="sample in item.definition.samples" :key="sample.id"><h3>{{ sample.id }}</h3><p>Source: {{ sample.source }} · Valid: {{ sample.valid }}</p><pre>{{ sample.input }} → {{ sample.expected ?? 'No expected value' }}</pre></article></section>
    <section id="evidence"><h2>Evidence</h2><p v-for="report in item.reports" :key="`${report.case.repo}/${report.case.language}/${report.case.suite}/${report.case.case_id}`">{{ report.case.repo }} · {{ report.case.language }} · {{ report.case.suite }} · {{ report.case.case_id }} · {{ report.outcome }} · {{ report.command }} · <a :href="report.repo_url">{{ report.repo_url }}</a> · <code>{{ report.commit }}</code></p></section>
    <section id="signoffs"><h2>Sign-offs</h2><article v-for="sign in item.sign_offs" :key="`${sign.stage}/${sign.reviewer}`"><h3>{{ sign.stage === 'first' ? 'First review' : 'QA review' }}</h3><p>Submitted by {{ sign.reviewer }} · {{ sign.outcome }} · {{ readable(sign.at) }}</p><p>{{ sign.notes }}</p></article></section>
    <section id="references"><h2>References</h2><p>Used by: <span v-if="!item.used_by.length">none</span><button v-for="pin in item.used_by" :key="pin.digest" @click="open(pin.key.name, pin.key.version)">{{ pin.key.name }} · {{ pin.key.version }}</button></p><p>Uses: <span v-if="!item.definition.references.length">none</span><button v-for="key in item.definition.references" :key="`${key.name}/${key.version}`" @click="open(key.name, key.version)">{{ key.name }} · {{ key.version }}</button></p></section>
    <section :id="`history-${item.pin.digest}`"><h2>History</h2><ol><li v-for="(entry, index) in item.history" :key="`${entry.at}/${entry.action}/${entry.actor}/${index}`">{{ entry.action }} · {{ entry.actor }} · {{ readable(entry.at) }}</li></ol></section>
  </section>
</template>
