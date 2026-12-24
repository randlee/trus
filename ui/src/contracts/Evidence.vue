<script setup lang="ts">
import type { StoredType } from './wire';
import { evidenceCases } from './state';
defineProps<{ item: StoredType | null; open: (name: string, version: string) => void }>();
function readable(at: number) { return new Date(at * 1000).toLocaleString('en-US', { timeZone: 'UTC', timeZoneName: 'short' }); }
</script>
<template>
  <section v-if="item">
    <h1>Evidence report · {{ item.pin.key.name }} · {{ item.pin.key.version }}</h1>
    <p>Pin digest: <code>{{ item.pin.digest }}</code> · Evidence digest: <code>{{ item.evidence_digest }}</code></p>
    <button @click="open(item.pin.key.name, item.pin.key.version)">Open type details</button>
    <article v-for="group in evidenceCases(item)" :key="group.id">
      <h2>{{ group.key.repo }} / {{ group.key.language }} / {{ group.key.suite }} / {{ group.key.case_id }}</h2>
      <p v-if="!group.reports.length">Missing</p>
      <section v-for="(report, index) in group.reports" :key="`${group.id}/${report.commit}/${index}`">
        <p>{{ report.outcome }} · {{ report.command }} · <a :href="report.repo_url">{{ report.repo_url }}</a> · <code>{{ report.commit }}</code></p>
        <ul><li v-for="artifact in report.artifacts" :key="`${artifact.path}/${artifact.digest}`">{{ artifact.path }} · <code>{{ artifact.digest }}</code></li></ul>
      </section>
    </article>
    <section><h2>QA review</h2><article v-for="sign in item.sign_offs.filter(value => value.stage === 'qa')" :key="`${sign.reviewer}/${sign.at}`"><p>{{ sign.reviewer }} · {{ sign.outcome }} · {{ readable(sign.at) }}</p><p>{{ sign.notes }}</p><p v-if="sign.evidence_digest">Evidence digest: <code>{{ sign.evidence_digest }}</code></p></article><p v-if="!item.sign_offs.some(sign => sign.stage === 'qa')">No QA review recorded.</p></section>
  </section>
  <section v-else><h1>Evidence report</h1><p>Select a type version to view its evidence.</p></section>
</template>
