<script setup lang="ts">
import type { StoredType } from './wire';
import { evidenceCases, readable } from './state';
defineProps<{ item: StoredType | null; open: (name: string, version: string) => void; embedded?: boolean; status?: 'unselected' | 'loading' | 'failed' | 'ready'; selected?: { key: { name: string; version: string } } }>();
</script>
<template>
  <section v-if="status === 'loading'">
    <h1>Evidence report · {{ selected?.key.name }} · {{ selected?.key.version }}</h1>
    <p role="status">Loading evidence…</p>
  </section>
  <section v-else-if="status === 'failed'">
    <h1>Evidence report · {{ selected?.key.name }} · {{ selected?.key.version }}</h1>
    <p role="status">Evidence could not be loaded.</p>
  </section>
  <section v-else-if="item">
    <template v-if="!embedded">
      <h1>Evidence report · {{ item.pin.key.name }} · {{ item.pin.key.version }}</h1>
      <p>Pin digest: <code>{{ item.pin.digest }}</code> · Evidence digest: <code>{{ item.evidence_digest }}</code></p>
      <button @click="open(item.pin.key.name, item.pin.key.version)">Open type details</button>
    </template>
    <article v-for="group in evidenceCases(item)" :key="group.id">
      <h2>{{ group.key.repo }} / {{ group.key.language }} / {{ group.key.suite }} / {{ group.key.case_id }}</h2>
      <p v-if="!group.report" role="status" class="status bad">Missing</p>
      <section v-if="group.report" :key="group.id">
        <p><span role="status" class="status" :class="{ good: group.report.outcome === 'pass', bad: group.report.outcome === 'fail' }">{{ group.report.outcome }}</span> · {{ group.report.command }} · <a :href="group.report.repo_url">{{ group.report.repo_url }}</a> · <code>{{ group.report.commit }}</code></p>
        <ul><li v-for="artifact in group.report.artifacts" :key="`${artifact.path}/${artifact.digest}`">{{ artifact.path }} · <code>{{ artifact.digest }}</code></li></ul>
      </section>
    </article>
    <section id="signoffs"><h2>Sign-offs</h2>
      <article v-for="sign in item.sign_offs" :key="JSON.stringify([sign.stage, sign.reviewer, sign.at])">
        <h3>{{ sign.stage === 'first' ? 'First review' : 'QA review' }}</h3>
        <p>Submitted by {{ sign.reviewer }} · {{ sign.outcome }} · {{ readable(sign.at) }}</p>
        <p>{{ sign.notes }}</p><p v-if="sign.evidence_digest">Evidence digest: <code>{{ sign.evidence_digest }}</code></p>
      </article>
      <p v-if="!item.sign_offs.length">No sign-offs recorded.</p>
    </section>
  </section>
  <section v-else><h1>Evidence report</h1><p>Select a type version to view its evidence.</p></section>
</template>
