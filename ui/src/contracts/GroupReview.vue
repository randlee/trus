<script setup lang="ts">
import type { GroupReview as Review, StoredType } from './wire';
import { nextTick, ref, watch } from 'vue';
const props = defineProps<{ review: Review | null; details: StoredType[];
  confirm: () => void; cancel: () => void; signedIn: boolean; busy: boolean }>();
const panel = ref<HTMLElement>();
watch(() => props.review, async review => {
  if (!review) return;
  await nextTick();
  if (props.review === review) panel.value?.focus();
});
function signOffs(item: StoredType, review: Review | null) {
  const action = review?.group.action;
  if (!action) return [];
  return item.sign_offs.filter(sign => action === 'lock' ? sign.stage === 'first' : sign.stage === 'qa');
}
</script>
<template>
  <section v-if="review" ref="panel" class="panel" aria-label="Group confirmation" tabindex="-1">
    <h2>Confirm {{ review.group.action }}</h2>
    <ul><li v-for="item in review.group.selection" :key="item.pin.digest">Selected {{ item.pin.key.name }} · {{ item.pin.key.version }}</li></ul>
    <p v-if="review.group.action === 'lock'">Confirming locks the selected proposed types.</p>
    <p v-else-if="review.group.action === 'unlock'">Confirming returns the selected locked types to Proposed and clears their reports and QA.</p>
    <p v-else>Confirming permanently releases the selected locked types using the evidence and QA shown below.</p>
    <article v-for="item in details" :key="item.pin.digest">
      <h4>{{ item.pin.key.name }} · {{ item.pin.key.version }}</h4>
      <h3 v-if="review.group.action === 'lock'">Current first sign-offs</h3>
      <p v-for="sign in signOffs(item, review)" :key="`${item.pin.digest}/${sign.stage}/${sign.reviewer}`">{{ sign.stage }} · {{ sign.reviewer }} · {{ sign.outcome }} · {{ sign.notes }} · {{ new Date(sign.at * 1000).toISOString() }}</p>
      <div v-if="review.group.action === 'release'">
        <h3>Accepted evidence</h3>
        <p>Evidence digest: {{ item.evidence_digest }}</p>
        <div v-for="report in item.reports" :key="`${report.case.repo}/${report.case.language}/${report.case.suite}/${report.case.case_id}`">
          <p>{{ report.case.repo }} · {{ report.case.language }} · {{ report.case.suite }} · {{ report.case.case_id }} · {{ report.outcome }} · {{ report.repo_url }} · {{ report.commit }}</p>
          <ul><li v-for="artifact in report.artifacts" :key="`${artifact.path}/${artifact.digest}`">{{ artifact.path }} · {{ artifact.digest }}</li></ul>
        </div>
      </div>
    </article>
    <ul><li v-for="omission in review.omitted" :key="`${omission.key.name}/${omission.key.version}/${omission.code}`">Omitted {{ omission.key.name }} · {{ omission.key.version }}: {{ omission.reason }}</li></ul>
    <p v-if="!signedIn">Sign in to confirm</p>
    <p v-if="busy" role="status">{{ review.group.action }} in progress</p>
    <button :disabled="busy || !review.group.selection.length || !signedIn" @click="confirm">Confirm {{ review.group.action }}</button>
    <button :disabled="busy" @click="cancel">Cancel</button>
  </section>
</template>
