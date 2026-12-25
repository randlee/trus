<script lang="ts">
import type { GroupReview as Review, StoredType } from './wire';
export type ApprovalRow = { current: StoredType; prior: StoredType | null; priorUnavailable: boolean };
export type ApprovalProps = { review: Review | null; rows: ApprovalRow[]; acknowledged: boolean; ready: boolean; busy: boolean };
</script>
<script setup lang="ts">
import { computed } from 'vue';
import PageHeader from './PageHeader.vue';
import { compareFields, projectFields, type SchemaField } from './schemaFields';
import { evidenceCases, readable } from './state';

const props = defineProps<ApprovalProps>();
const emit = defineEmits<{ acknowledgement: [checked: boolean]; confirm: []; cancel: [] }>();
const effects = {
  lock: 'Lock the selected proposed types and hold their definitions fixed while evidence is collected.',
  unlock: 'Return the selected types to Proposed and clear their reports and QA sign-offs.',
  release: 'Release is permanent. If any selected type cannot be released, none are released.',
};
const rowKey = ({ pin, review_token }: StoredType | Review['group']['selection'][number]) =>
  JSON.stringify([pin.key.name, pin.key.version, pin.digest, review_token]);
const selections = computed(() => {
  const rows = new Map(props.rows.map(row => [rowKey(row.current), row]));
  return props.review?.group.selection.map(selected => {
    const row = rows.get(rowKey(selected));
    const after = row && projectFields(row.current.definition.schema);
    const before = row?.prior && !row.priorUnavailable ? projectFields(row.prior.definition.schema) : null;
    const stage = props.review?.group.action === 'lock' ? 'first' : 'qa';
    return { selected, row, after, before, changes: after && before ? compareFields(before, after) : [],
      signs: row?.current.sign_offs.filter(sign => sign.stage === stage) ?? [],
      cases: row ? evidenceCases(row.current) : [] };
  }) ?? [];
});
const canAcknowledge = computed(() => props.ready && !props.busy && selections.value.length > 0 &&
  selections.value.every(({ row }) => row !== undefined && !row.priorUnavailable));
const canConfirm = computed(() => canAcknowledge.value && props.acknowledged);
const facts = (field: SchemaField) => [field.type, field.required ? 'required' : 'optional',
  Object.keys(field.limits).length ? JSON.stringify(field.limits) : '', field.description].filter(Boolean).join(' · ');
</script>

<template>
  <PageHeader :title="review ? `Review ${review.group.action}` : 'Group approval'">
    <section class="page-approval" aria-label="Group confirmation">
      <p v-if="!review" role="status">No reviewed group available.</p>
      <template v-else>
        <p>{{ effects[review.group.action] }}</p>
        <p v-if="!selections.length">No types are included in this group.</p>
        <article v-for="entry in selections" :key="rowKey(entry.selected)">
          <h2>{{ entry.selected.pin.key.name }} · {{ entry.selected.pin.key.version }}</h2>
          <p>Pin digest <code>{{ entry.selected.pin.digest }}</code></p>
          <p v-if="!entry.row" role="status">Selected type details unavailable.</p>
          <template v-else>
            <h3>Field changes</h3>
            <p v-if="entry.row.priorUnavailable" role="status">Previous version unavailable.</p>
            <p v-else-if="entry.after?.status !== 'complete' || (entry.before && entry.before.status !== 'complete')" role="status">Field comparison incomplete.</p>
            <template v-else-if="!entry.before">
              <p>First version.</p>
              <ul><li v-for="field in entry.after.rows" :key="field.pointer">{{ field.label }} · {{ facts(field) }}</li></ul>
            </template>
            <p v-else-if="!entry.changes.length">No projected fields changed.</p>
            <ul v-else>
              <li v-for="change in entry.changes" :key="change.after?.pointer ?? change.before?.pointer">
                <strong>{{ change.kind }} · {{ change.after?.label ?? change.before?.label }}</strong>
                <p v-if="change.before">Before · {{ facts(change.before) }}</p>
                <p v-if="change.after">After · {{ facts(change.after) }}</p>
              </li>
            </ul>
            <h3>{{ review.group.action === 'lock' ? 'First sign-offs' : 'QA sign-offs' }}</h3>
            <p v-if="!entry.signs.length">No current sign-off recorded.</p>
            <div v-for="sign in entry.signs" :key="sign.reviewer">
              <p>{{ sign.reviewer }} · {{ sign.outcome }} · {{ readable(sign.at) }}</p>
              <p>{{ sign.notes }}</p><p v-if="sign.evidence_digest">Evidence digest <code>{{ sign.evidence_digest }}</code></p>
            </div>
            <h3>Case evidence</h3>
            <p>Evidence digest <code>{{ entry.row.current.evidence_digest }}</code></p>
            <p v-if="!entry.cases.length">No case evidence recorded.</p>
            <div v-for="group in entry.cases" :key="group.id">
              <h4>{{ group.key.repo }} / {{ group.key.language }} / {{ group.key.suite }} / {{ group.key.case_id }}</h4>
              <p v-if="!group.report" role="status">Missing case report.</p>
              <template v-else>
                <p>{{ group.report.outcome }} · <a :href="group.report.repo_url">{{ group.report.repo_url }}</a> · <code>{{ group.report.commit }}</code></p>
                <p><code>{{ group.report.command }}</code></p>
                <ul><li v-for="artifact in group.report.artifacts" :key="JSON.stringify([artifact.path, artifact.digest])">{{ artifact.path }} · <code>{{ artifact.digest }}</code></li></ul>
              </template>
            </div>
          </template>
        </article>
        <section v-if="review.omitted.length" aria-label="Excluded types">
          <h2>Excluded types</h2>
          <ul><li v-for="omission in review.omitted" :key="JSON.stringify([omission.key, omission.code])">{{ omission.key.name }} · {{ omission.key.version }} · {{ omission.code }} · {{ omission.reason }}</li></ul>
        </section>
      </template>
    </section>
    <template #actions>
      <label><input type="checkbox" :checked="acknowledged" :disabled="!canAcknowledge"
        @change="canAcknowledge && emit('acknowledgement', ($event.target as HTMLInputElement).checked)" /> I have reviewed the changes above</label>
      <p v-if="busy" role="status">Transition in progress.</p>
      <button type="button" :disabled="busy" @click="emit('cancel')">Cancel</button>
      <button type="button" :disabled="!canConfirm" @click="canConfirm && emit('confirm')">Confirm {{ review?.group.action }}</button>
    </template>
  </PageHeader>
</template>
