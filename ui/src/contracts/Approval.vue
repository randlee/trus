<script lang="ts">
import type { GroupReview as Review, StoredType } from './wire';
export type ApprovalRow = { current: StoredType; prior: StoredType | null; priorUnavailable: boolean };
export type ApprovalProps = { review: Review | null; rows: ApprovalRow[]; acknowledged: boolean; ready: boolean; busy: boolean };
</script>
<script setup lang="ts">
import { computed } from 'vue';
import PageHeader from './PageHeader.vue';
import CodeBlock from './CodeBlock.vue';
import { compareFields, projectFields, type SchemaField } from './schemaFields';
import { evidenceCases, readable } from './state';

const props = defineProps<ApprovalProps>();
const emit = defineEmits<{ acknowledgement: [checked: boolean]; confirm: []; cancel: [] }>();
const effects = {
  lock: 'Lock the selected proposed types; evidence already collected for this exact pin carries through, and the definition stays fixed.',
  unlock: 'Return the selected types to Proposed and clear their reports and QA sign-offs.',
  release: 'Release is permanent. If any selected type cannot be released, none are released.',
};
const rowKey = ({ pin, review_token }: StoredType | Review['group']['selection'][number]) =>
  JSON.stringify([pin.key.name, pin.key.version, pin.digest, review_token]);
const metadata = [['layout', 'Stored layout'], ['enum_text', 'Stored enum text']] as const;
const sourceFiles = ({ definition }: StoredType) => [
  definition.model, definition.schema, Object.entries(definition.renderings).sort(),
  definition.kind, definition.references, definition.required_cases,
  ...metadata.map(([key]) => definition[key] ?? null),
];
const selections = computed(() => {
  const rows = new Map(props.rows.map(row => [rowKey(row.current), row]));
  return props.review?.group.selection.map(selected => {
    const row = rows.get(rowKey(selected));
    const after = row && projectFields(row.current.definition.schema);
    const prior = row?.priorUnavailable ? null : row?.prior;
    const before = prior ? projectFields(prior.definition.schema) : null;
    const stage = props.review?.group.action === 'lock' ? 'first' : 'qa';
    const cases = row ? evidenceCases(row.current) : [], requiredCases = row?.current.definition.required_cases.length ?? 0;
    return { selected, row, after, before, prior, changes: after && before ? compareFields(before, after) : [],
      sourceChanged: row && prior && JSON.stringify(sourceFiles(row.current)) !== JSON.stringify(sourceFiles(prior)),
      samplesChanged: row && prior && JSON.stringify(row.current.definition.samples) !== JSON.stringify(prior.definition.samples),
      signs: row?.current.sign_offs.filter(sign => sign.stage === stage) ?? [],
      cases, requiredCases };
  }) ?? [];
});
const heading = computed(() => {
  const action = props.review?.group.action;
  const count = selections.value.length;
  return action ? `${action[0]!.toUpperCase()}${action.slice(1)} ${count} ${count === 1 ? 'type' : 'types'}?` : 'Group approval';
});
const canAcknowledge = computed(() => props.ready && !props.busy && selections.value.length > 0 &&
  selections.value.every(({ row }) => row !== undefined && !row.priorUnavailable));
const canConfirm = computed(() => canAcknowledge.value && props.acknowledged);
const facts = (field: SchemaField) => [field.type, field.required ? 'required' : 'optional',
  Object.keys(field.limits).length ? JSON.stringify(field.limits) : '', field.description].filter(Boolean).join(' · ');
</script>

<template>
  <PageHeader :title="heading" class="approval-shell" actionbar>
    <section class="page-approval" aria-label="Group confirmation">
      <p v-if="!review" role="status">No reviewed group available.</p>
      <template v-else>
        <p>{{ effects[review.group.action] }}</p>
        <p v-if="!selections.length">No types are included in this group.</p>
        <article v-for="entry in selections" :key="rowKey(entry.selected)" class="approval-card">
          <header class="approval-card__top">
            <h2>{{ entry.selected.pin.key.name }} · {{ entry.selected.pin.key.version }}</h2>
            <span v-if="entry.before">Compared with {{ entry.row?.prior?.pin.key.version }}</span>
            <span v-if="entry.row" class="page-state">{{ entry.cases.slice(0, entry.requiredCases).filter(group => group.report?.outcome === 'pass').length }}/{{ entry.requiredCases }} required cases passed</span>
            <span v-if="entry.row" class="page-state">{{ entry.signs.filter(sign => sign.outcome === 'pass').length }}/{{ entry.signs.length }} {{ review.group.action === 'lock' ? 'first' : 'QA' }} sign-offs passed</span>
          </header>
          <p>Pin digest <code>{{ entry.selected.pin.digest }}</code></p>
          <p v-if="!entry.row" role="status">Selected type details unavailable.</p>
          <template v-else>
            <h3>{{ entry.before || entry.row.priorUnavailable ? 'Field changes' : 'Fields' }}</h3>
            <p v-if="!entry.before && !entry.row.priorUnavailable">No released predecessor.</p>
            <p v-if="entry.row.priorUnavailable" role="status">Previous version unavailable.</p>
            <p v-else-if="entry.after?.status !== 'complete' || (entry.before && entry.before.status !== 'complete')" role="status">Field comparison incomplete.</p>
            <template v-else-if="!entry.before">
              <table aria-label="Current version fields"><thead><tr><th>Field</th><th>Definition</th></tr></thead>
                <tbody><tr v-for="field in entry.after.rows" :key="field.pointer"><th scope="row">{{ field.label }}</th><td>{{ facts(field) }}</td></tr></tbody>
              </table>
            </template>
            <p v-else-if="!entry.changes.length">{{ entry.sourceChanged ? 'Stored source changed outside the field table.' : 'No projected fields changed.' }}</p>
            <table v-else aria-label="Field changes"><thead><tr><th>Field</th><th>Change</th><th>Before</th><th>After</th></tr></thead>
              <tbody><tr v-for="change in entry.changes" :key="change.after?.pointer ?? change.before?.pointer">
                <th scope="row">{{ change.after?.label ?? change.before?.label }}</th><td>{{ change.kind }}</td>
                <td>{{ change.before ? facts(change.before) : '—' }}</td><td>{{ change.after ? facts(change.after) : '—' }}</td>
              </tr></tbody>
            </table>
            <section aria-label="Sample comparison">
              <h3>Examples</h3>
              <p v-if="entry.samplesChanged && !entry.changes.length && !entry.sourceChanged" role="status">Only examples changed; projected fields are unchanged.</p>
              <template v-for="side in [{ label: 'Current', samples: entry.row.current.definition.samples }, { label: 'Previous', samples: entry.prior?.definition.samples }]" :key="side.label">
                <section v-if="side.samples" :aria-label="`${side.label} samples`">
                  <p v-if="!side.samples.length">No {{ side.label.toLowerCase() }} examples.</p>
                  <article v-for="sample in side.samples" :key="sample.id">
                    <h5>{{ sample.id }}</h5>
                    <p>Source: {{ sample.source }} · Valid: {{ sample.valid }}</p>
                    <p>Input</p><pre>{{ sample.input }}</pre>
                    <p>Expected output</p><pre>{{ sample.expected ?? 'No expected value' }}</pre>
                  </article>
                </section>
              </template>
            </section>
            <details>
              <summary>Exact stored source</summary>
              <template v-for="side in [{ label: 'Current', item: entry.row.current }, { label: 'Previous', item: entry.prior }]" :key="side.label">
                <section v-if="side.item" class="approval-source" :aria-label="`${side.label} version ${side.item.pin.key.version}`">
                  <h4>{{ side.label }} version {{ side.item.pin.key.version }}</h4>
                  <h5>Submitted model</h5><CodeBlock :code="side.item.definition.model" language="python" />
                  <h5>JSON Schema</h5><CodeBlock :code="side.item.definition.schema" language="json" />
                  <div v-for="(text, language) in side.item.definition.renderings" :key="language"><h5>{{ language }} rendering</h5><CodeBlock :code="text" :language="String(language)" /></div>
                  <template v-for="[key, label] in metadata" :key="key">
                    <template v-if="entry.row.current.definition[key] != null || entry.prior?.definition[key] != null">
                      <h5>{{ label }}</h5><pre v-if="side.item.definition[key] != null" tabindex="0">{{ JSON.stringify(side.item.definition[key], null, 2) }}</pre>
                      <p v-else>Not stored.</p>
                    </template>
                  </template>
                </section>
              </template>
            </details>
            <details>
              <summary>Evidence and sign-offs</summary>
              <p>Evidence digest <code>{{ entry.row.current.evidence_digest }}</code></p>
              <h3>{{ review.group.action === 'lock' ? 'First sign-offs' : 'QA sign-offs' }}</h3>
              <p v-if="!entry.signs.length">No current sign-off recorded.</p>
              <div v-for="sign in entry.signs" :key="sign.reviewer">
                <p>{{ sign.reviewer }} · {{ sign.outcome }} · {{ readable(sign.at) }}</p>
                <p class="review-note">{{ sign.notes }}</p>
                <p v-if="sign.evidence_digest && sign.evidence_digest !== entry.row.current.evidence_digest">Signed evidence digest <code>{{ sign.evidence_digest }}</code></p>
              </div>
              <h3>Case evidence</h3>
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
            </details>
          </template>
        </article>
        <section v-if="review.omitted.length" class="approval-card" aria-label="Excluded types">
          <h2>Excluded types</h2>
          <ul><li v-for="omission in review.omitted" :key="JSON.stringify([omission.key, omission.code])">{{ omission.key.name }} · {{ omission.key.version }} · {{ omission.code }} · {{ omission.reason }}</li></ul>
        </section>
      </template>
    </section>
    <template #actions>
      <label class="approval-ack"><input type="checkbox" :checked="acknowledged" :disabled="!canAcknowledge"
        @change="canAcknowledge && emit('acknowledgement', ($event.target as HTMLInputElement).checked)" /> I have reviewed the changes above</label>
      <p v-if="busy" role="status">Transition in progress.</p>
      <button type="button" class="approval-cancel" :disabled="busy" @click="emit('cancel')">Cancel</button>
      <button type="button" class="page-actionbar__primary" :disabled="!canConfirm" @click="canConfirm && emit('confirm')">Confirm {{ review?.group.action }}</button>
    </template>
  </PageHeader>
</template>
<style scoped>
.approval-shell { display: flex; flex-direction: column; padding-bottom: 0; }
.approval-shell :deep(.page-content) { flex: 1; }
.approval-shell :deep(.page-actionbar) { position: sticky; }
.approval-card { background: var(--card); border: 1px solid var(--bd); border-radius: 12px; padding: 1rem; margin-bottom: 1rem; overflow-wrap: anywhere; }
.approval-card__top { display: flex; align-items: center; flex-wrap: wrap; gap: .5rem 1rem; }
.approval-card h2 { margin: 0; }
.approval-card table { width: 100%; table-layout: fixed; border-collapse: collapse; }
.approval-card th, .approval-card td { padding: .5rem; border-bottom: 1px solid var(--bd); text-align: left; vertical-align: top; }
.approval-card details { margin-top: .75rem; padding-top: .75rem; border-top: 1px solid var(--bd); }
.approval-source pre { max-width: 100%; overflow-x: auto; white-space: pre; }
.approval-card summary { cursor: pointer; font-weight: 600; }
.approval-ack { flex-grow: 1; }
.approval-cancel { margin-inline-start: auto; }
@media (max-width: 600px) { .approval-ack { flex-basis: 100%; } }
</style>
