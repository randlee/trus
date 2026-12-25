<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import Evidence from './Evidence.vue';
import type { TypeTab } from './routes';
import { compareFields, projectFields, type SchemaField } from './schemaFields';
import type { Action, StoredType, TypeSummary } from './wire';
import { displayStatus, evidenceCases, readable } from './state';

const props = defineProps<{ item: StoredType | null; summary: TypeSummary | null; previous: StoredType | null; open: (name: string, version: string) => void; tab?: TypeTab; language?: string; versions?: string[] }>();
const emit = defineEmits<{ review: [action: Action, keys: { name: string; version: string }[]]; evidence: []; tab: [tab: TypeTab]; language: [language: string] }>();
const tabs: TypeTab[] = ['overview', 'changes', 'code', 'evidence', 'history'];
const show = (tab: TypeTab) => props.tab === undefined || props.tab === tab;
const fields = computed(() => projectFields(props.item?.definition.schema ?? ''));
const priorFields = computed(() => props.previous ? projectFields(props.previous.definition.schema) : null);
const priorUnavailable = computed(() => {
  const expected = props.summary?.previous, actual = props.previous?.pin;
  return Boolean(expected && (actual?.digest !== expected.digest ||
    actual?.key.name !== expected.key.name || actual?.key.version !== expected.key.version));
});
const changes = computed(() => priorFields.value && !priorUnavailable.value ? compareFields(priorFields.value, fields.value) : []);
const sources = computed(() => {
  const definition = props.item?.definition;
  return definition ? [
    { id: 'python', name: 'Submitted model', text: definition.model },
    { id: 'schema', name: 'JSON Schema', text: definition.schema },
    ...Object.entries(definition.renderings).map(([name, text]) => ({
      id: /^(python$|schema$|rendering:)/.test(name) ? `rendering:${name}` : name, name, text,
    })),
  ] : [];
});
const source = computed(() => sources.value.find(entry => entry.id === (props.language ?? 'python')));
const copyStatus = ref('');
watch(() => [props.item?.pin.digest, props.language], () => { copyStatus.value = ''; });
async function copySource() {
  try {
    if (!source.value || !navigator.clipboard?.writeText) throw new Error('Clipboard unavailable');
    await navigator.clipboard.writeText(source.value.text);
    copyStatus.value = 'Copied source.';
  } catch { copyStatus.value = 'Could not copy source.'; }
}
const fieldChange = (field: SchemaField) => changes.value.find(change => change.after?.pointer === field.pointer)?.kind;
const statusText = (row: TypeSummary) => displayStatus(row) === 'ready' ? 'Ready to release' : row.state === 'proposed' ? 'Ready to lock' : displayStatus(row);
const visibleFields = computed(() => fields.value.rows.filter(field => field.pointer || Object.keys(field.limits).length || field.description));
const fieldLabel = (field: SchemaField) => field.pointer ? field.label : 'Schema constraints';
const readableLimits = (limits: SchemaField['limits']) => Object.entries(limits).map(([key, value]) =>
  `${key.replace(/([A-Z])/g, ' $1').toLowerCase().replace(/^./, char => char.toUpperCase())} ${typeof value === 'object' ? JSON.stringify(value) : String(value)}`,
).join(' · ');
const fieldFacts = (field: SchemaField) => [field.type, field.required ? 'required' : 'optional',
  readableLimits(field.limits), field.description].filter(Boolean).join(' · ');
function pretty(value: unknown) { return JSON.stringify(value, null, 2) ?? String(value); }
function diff(before: string, after: string) {
  if (before === after) return [{ mark: '=', text: 'No changes; inputs are identical' }];
  const left = before === '' ? [] : before.split('\n'), right = after === '' ? [] : after.split('\n');
  if ((left.length + 1) * (right.length + 1) > 100_000) {
    let start = 0, end = 0;
    while (start < left.length && start < right.length && left[start] === right[start]) start += 1;
    while (end < left.length - start && end < right.length - start && left.at(-1 - end) === right.at(-1 - end)) end += 1;
    const old = left.slice(start, left.length - end), next = right.slice(start, right.length - end);
    const excerpt = (lines: string[]) => lines.length <= 39 ? lines : [...lines.slice(0, 20), ...lines.slice(-19)];
    if (old.length && next.length) return [
      { mark: '?', text: 'Coarse comparison incomplete; disjoint excerpts shown.' },
      ...excerpt(old).map(text => ({ mark: '?', text: `Before: ${text}` })),
      ...excerpt(next).map(text => ({ mark: '?', text: `After: ${text}` })),
    ];
    const changed = old.length ? old : next, mark = old.length ? '−' : '+';
    const limit = 80 - Number(start > 0) - Number(end > 0);
    const contextGap = { mark: '…', text: 'unchanged lines omitted; display incomplete' };
    const head = Math.ceil((limit - 1) / 2), tail = Math.floor((limit - 1) / 2);
    const visible = changed.length <= limit ? changed.map(text => ({ mark, text })) : [
      ...changed.slice(0, head).map(text => ({ mark, text })),
      { mark: '…', text: 'changed lines omitted; display incomplete' },
      ...changed.slice(-tail).map(text => ({ mark, text })),
    ];
    return [...(start ? [contextGap] : []), ...visible, ...(end ? [contextGap] : [])];
  }
  const width = right.length + 1, table = new Uint32Array((left.length + 1) * width);
  for (let i = left.length - 1; i >= 0; i--) for (let j = right.length - 1; j >= 0; j--) {
    table[i * width + j] = left[i] === right[j] ? table[(i + 1) * width + j + 1]! + 1 : Math.max(table[(i + 1) * width + j]!, table[i * width + j + 1]!);
  }
  const rows: { mark: string; text: string }[] = [];
  let i = 0, j = 0;
  while (i < left.length || j < right.length) {
    if (i < left.length && j < right.length && left[i] === right[j]) rows.push({ mark: '=', text: left[i++]! }), j++;
    else if (i < left.length && j < right.length && left.length - i === right.length - j && left[i + 1] !== right[j] && left[i] !== right[j + 1] && table[(i + 1) * width + j]! === table[i * width + j + 1]!) rows.push({ mark: '−', text: left[i++]! }, { mark: '+', text: right[j++]! });
    else if (j < right.length && (i === left.length || table[i * width + j + 1]! > table[(i + 1) * width + j]!)) rows.push({ mark: '+', text: right[j++]! });
    else rows.push({ mark: '−', text: left[i++]! });
  }
  const included = new Set<number>([-1, rows.length]);
  let size = 1;
  const include = (index: number) => {
    if (included.has(index)) return;
    // The row replaces one gap marker with itself and up to two smaller gaps.
    const cost = Number(!included.has(index - 1)) + Number(!included.has(index + 1));
    if (size + cost <= 80) included.add(index), size += cost;
  };
  const changes = rows.flatMap((row, index) => row.mark === '=' ? [] : [index]);
  for (let first = 0, last = changes.length - 1; first <= last; first++, last--) {
    include(changes[first]!);
    include(changes[last]!);
  }
  for (const index of [...included]) for (const context of [index - 1, index + 1]) {
    if (rows[context]?.mark === '=') include(context);
  }
  const result: typeof rows = [];
  let prior = -1;
  for (const index of [...included].sort((a, b) => a - b).slice(1)) {
    if (index > prior + 1) {
      const gap = rows.slice(prior + 1, index);
      const changed = gap.some(row => row.mark !== '='), unchanged = gap.some(row => row.mark === '=');
      const kind = changed && unchanged ? 'changed and unchanged' : changed ? 'changed' : 'unchanged';
      result.push({ mark: '…', text: `${kind} lines omitted` });
    }
    if (index < rows.length) result.push(rows[index]!);
    prior = index;
  }
  return result;
}
</script>
<template>
  <section v-if="item && summary" class="page-type">
    <div class="type-breadcrumb"><a href="#/types">Types</a> / {{ item.pin.key.name }}</div>
    <header class="type-heading">
      <div><h1>{{ item.pin.key.name }} · {{ item.pin.key.version }}</h1>
        <p>Kind: {{ item.definition.kind }} · Status: <span role="status" class="page-state" :class="`page-state--${displayStatus(summary)}`">{{ statusText(summary) }}</span></p>
        <label v-if="versions && versions.length > 1">Version <select aria-label="Type version" :value="item.pin.key.version" @change="open(item.pin.key.name, ($event.target as HTMLSelectElement).value)"><option v-for="version in versions" :key="version" :value="version">{{ version }}</option></select></label>
      </div>
      <div v-if="item.state !== 'draft'" class="actions type-actions">
        <button v-if="item.state === 'proposed'" @click="emit('review', 'lock', [item.pin.key])">Lock</button>
        <button v-if="item.state === 'locked'" @click="emit('review', 'unlock', [item.pin.key])">Unlock</button>
        <button v-if="item.state === 'locked'" class="primary" :disabled="Boolean(summary.release_blocker)" @click="emit('review', 'release', [item.pin.key])">Review release</button>
      </div>
    </header>
    <details class="technical-ids"><summary>Technical IDs</summary><p>Pin digest: <code>{{ item.pin.digest }}</code></p><p>Lock ID: <code>{{ item.lock_id ?? 'none' }}</code></p><p>Evidence digest: <code>{{ item.evidence_digest }}</code></p></details>
    <p v-if="summary.release_blocker" class="type-notice">Release status: {{ summary.release_blocker.reason }}</p>
    <nav v-if="tab !== undefined" class="page-header__tabs" aria-label="Type details">
      <button v-for="entry in tabs" :key="entry" class="page-tab" :class="{ 'page-tab--active': tab === entry }"
        :aria-current="tab === entry ? 'page' : undefined" @click="emit('tab', entry)">{{ entry[0]!.toUpperCase() + entry.slice(1) }}
        <span v-if="entry === 'changes' && priorFields?.status === 'complete' && fields.status === 'complete' && !priorUnavailable" class="tab-count" aria-hidden="true" title="Projected field changes">{{ changes.length }}</span>
        <span v-if="entry === 'evidence'" class="tab-count" aria-hidden="true" title="Required cases passing">{{ evidenceCases(item).slice(0, item.definition.required_cases.length).filter(group => group.report?.outcome === 'pass').length }}/{{ item.definition.required_cases.length }}</span>
      </button>
    </nav>
    <div v-if="show('overview')" class="type-grid"><div class="type-main">
    <section v-if="show('overview')" id="fields" class="type-card type-fields">
      <h2>{{ item.definition.kind === 'enum' ? 'Values' : 'Fields' }}</h2>
      <p v-if="fields.status !== 'complete'" role="status">Schema fields {{ fields.status }}.</p>
      <div v-if="visibleFields.length" class="table-scroll" role="region" aria-label="Schema fields" tabindex="0"><table><thead><tr><th>Field</th><th>Type</th><th>Limits</th><th>Required</th><th>Description</th></tr></thead>
        <tbody><tr v-for="field in visibleFields" :key="field.pointer" :class="{ nested: field.pointer.split('/properties/').length > 2, [fieldChange(field) ?? '']: true }">
          <th scope="row"><code>{{ fieldLabel(field) }}</code> <small v-if="fieldChange(field)">{{ fieldChange(field) }}</small></th><td>{{ field.type }}</td><td>{{ readableLimits(field.limits) || '—' }}</td>
          <td>{{ field.required ? 'Yes' : 'Optional' }}</td><td>{{ field.description ?? '—' }}</td>
        </tr></tbody>
      </table></div>
    </section>
    <section v-if="show('overview')" id="samples" class="type-card"><h2>Examples</h2><article v-for="sample in item.definition.samples" :key="sample.id"><h3>{{ sample.id }}</h3><p>Source: {{ sample.source }} · Valid: {{ sample.valid }}</p><pre>{{ sample.input }} → {{ sample.expected ?? 'No expected value' }}</pre></article></section>
    <section v-if="show('overview')" id="schema" class="type-card"><h2>Schema check</h2><p>{{ item.schema_match.outcome }} · {{ item.schema_match.command }}</p><p>Model SHA-256: <code>{{ item.schema_match.model_hash }}</code> · Schema SHA-256: <code>{{ item.schema_match.schema_hash }}</code></p>
      <template v-if="tab === undefined"><h3>JSON Schema</h3><pre>{{ item.definition.schema }}</pre>
        <h3>Submitted model</h3><pre>{{ item.definition.model }}</pre></template>
      <h3 v-if="item.definition.layout != null">Stored layout</h3><pre v-if="item.definition.layout != null">{{ pretty(item.definition.layout) }}</pre>
      <h3 v-if="item.definition.enum_text != null">Stored enum text</h3><pre v-if="item.definition.enum_text != null">{{ pretty(item.definition.enum_text) }}</pre>
    </section>
    <section v-if="show('overview')" id="references" class="type-card"><h2>References</h2><p>Used by: <span v-if="!item.used_by.length">none</span><button v-for="pin in item.used_by" :key="pin.digest" @click="open(pin.key.name, pin.key.version)">{{ pin.key.name }} · {{ pin.key.version }}</button></p><p>Uses: <span v-if="!item.definition.references.length">none</span><button v-for="key in item.definition.references" :key="`${key.name}/${key.version}`" @click="open(key.name, key.version)">{{ key.name }} · {{ key.version }}</button></p></section>
      </div>
        <aside>
          <section class="type-card"><h2>Progress</h2><ul class="progress">
            <li>Current status: {{ statusText(summary) }}</li>
            <li>First reviews: {{ item.sign_offs.filter(sign => sign.stage === 'first' && sign.outcome === 'pass').length }} passed</li>
            <li>Required cases: {{ evidenceCases(item).slice(0, item.definition.required_cases.length).filter(group => group.report?.outcome === 'pass').length }} / {{ item.definition.required_cases.length }} passing</li>
            <li>QA reviews: {{ item.sign_offs.filter(sign => sign.stage === 'qa' && sign.outcome === 'pass').length }} passed</li>
          </ul></section>
          <section class="type-card"><h2>Details</h2><p>Kind: {{ item.definition.kind }}</p><p>Release status: {{ summary.release_blocker?.reason ?? 'No blocker' }}</p>
          </section>
        </aside>
    </div>
    <section v-if="show('changes')" id="changes" class="type-card">
      <h2>Changes<span v-if="summary.previous && !priorUnavailable"> since {{ summary.previous.key.version }}</span></h2>
      <p>Change: {{ summary.change }}</p>
      <p v-if="priorUnavailable" role="status">Previous version unavailable. Comparison unavailable.</p>
      <template v-else>
        <p v-if="!priorFields">First version. No previous definition.</p>
        <p v-else-if="priorFields.status !== 'complete' || fields.status !== 'complete'" role="status">Field comparison incomplete.</p>
        <p v-else-if="!changes.length">{{ summary.change === 'unchanged' ? 'Definitions are identical.' : 'No projected fields changed.' }}</p>
        <div v-else class="table-scroll" role="region" aria-label="Field comparison" tabindex="0"><table aria-label="Field changes">
          <thead><tr><th>Field / change</th><th>Before</th><th>After</th></tr></thead><tbody>
            <tr v-for="change in changes" :key="change.after?.pointer ?? change.before?.pointer" :class="change.kind">
              <th scope="row">{{ change.kind }} · {{ fieldLabel((change.after ?? change.before)!) }}</th>
              <td>{{ change.before ? `Before · ${fieldFacts(change.before)}` : '—' }}</td><td>{{ change.after ? `After · ${fieldFacts(change.after)}` : '—' }}</td>
            </tr>
          </tbody></table></div>
        <h3>Model diff</h3>
        <pre><span v-for="(line, index) in diff(previous?.definition.model ?? summary.before ?? '', item.definition.model)" :key="`model/${index}`" :class="{ added: line.mark === '+', removed: line.mark === '−' }">{{ line.mark }} {{ line.text }}{{ '\n' }}</span></pre>
        <h3>JSON Schema diff</h3>
        <pre><span v-for="(line, index) in diff(previous?.definition.schema ?? '', item.definition.schema)" :key="`schema/${index}`" :class="{ added: line.mark === '+', removed: line.mark === '−' }">{{ line.mark }} {{ line.text }}{{ '\n' }}</span></pre>
        <div
          v-for="language in [...new Set([...Object.keys(previous?.definition.renderings ?? {}), ...Object.keys(item.definition.renderings)])].sort()"
          :key="language"
        >
          <h3>{{ language }} rendering diff</h3>
          <pre><span v-for="(line, index) in diff(previous?.definition.renderings[language] ?? '', item.definition.renderings[language] ?? '')" :key="`${language}/${index}`" :class="{ added: line.mark === '+', removed: line.mark === '−' }">{{ line.mark }} {{ line.text }}{{ '\n' }}</span></pre>
        </div>
      </template>
    </section>
    <section v-if="tab === 'code'" id="code" class="type-card">
      <h2>Code</h2>
      <label>Source <select :value="language ?? 'python'" @change="emit('language', ($event.target as HTMLSelectElement).value)">
        <option v-for="source in sources" :key="source.id" :value="source.id">{{ source.name }}</option>
      </select></label>
      <button :disabled="!source" @click="copySource">Copy source</button> <span role="status">{{ copyStatus }}</span>
      <pre v-if="source">{{ source.text }}</pre>
      <p v-else role="status">Source unavailable.</p>
    </section>
    <section v-if="tab === undefined" id="renderings"><h2>Renderings</h2><article v-for="(value, language) in item.definition.renderings" :key="language"><h3>{{ language }}</h3><pre>{{ value }}</pre></article></section>
    <section v-if="show('evidence')" id="evidence" class="type-card">
      <h2>Evidence</h2>
      <button v-if="tab === undefined" @click="emit('evidence')">Open evidence report</button>
      <Evidence :item="item" :open="open" embedded />
    </section>
    <section v-if="show('history')" :id="`history-${item.pin.digest}`" class="type-card"><h2>History</h2><ol><li v-for="(entry, index) in item.history" :key="`${entry.at}/${entry.action}/${entry.actor}/${index}`">{{ entry.action }} · {{ entry.actor }} · {{ readable(entry.at) }}</li></ol></section>
  </section>
</template>
<style scoped>
.page-type, .type-main, .type-grid, .type-card { min-width: 0; }
.type-breadcrumb { color: var(--fg2); margin: 1rem 0; overflow-wrap: anywhere; }
.type-heading { display: flex; align-items: start; justify-content: space-between; gap: 1rem; flex-wrap: wrap; }
.type-heading h1 { margin: 0; overflow-wrap: anywhere; }
.type-heading p { margin: .35rem 0; }
.type-actions { margin-left: auto; display: flex; gap: .5rem; }
.type-actions .primary { background: #2454d9; border-color: #2454d9; color: #fff; }
.type-actions .primary:disabled { opacity: .55; }
.technical-ids { overflow-wrap: anywhere; color: var(--fg2); }
.type-notice { background: var(--warnbg); color: var(--warn); padding: .75rem; border-radius: .5rem; }
.page-header__tabs .page-tab { border: 0; border-bottom: 3px solid transparent; border-radius: 0; background: transparent; font-weight: 600; }
.page-header__tabs .page-tab--active { border-color: #4872f0; }
.tab-count { border-radius: 1rem; background: var(--tile); padding: .1rem .45rem; margin-left: .25rem; }
.type-grid { display: grid; grid-template-columns: minmax(0, 1fr) minmax(220px, 300px); gap: 1rem; align-items: start; }
.type-card { background: var(--card); border: 1px solid var(--bd); border-radius: 12px; padding: 1rem; margin: 1rem 0; overflow-wrap: anywhere; }
.type-card h2 { margin-top: 0; }
.table-scroll { max-width: 100%; overflow-x: auto; }
table { width: 100%; min-width: 680px; table-layout: fixed; border-collapse: collapse; }
th:first-child { width: 30%; }
th, td { padding: .6rem; text-align: left; vertical-align: top; border-bottom: 1px solid var(--bd); }
.nested th { padding-left: 1.5rem; }
tr.added { background: var(--okbg); color: var(--fg); }
tr.changed { background: var(--warnbg); color: var(--fg); }
pre { max-width: 100%; box-sizing: border-box; white-space: pre; overflow: auto; }
code { overflow-wrap: anywhere; }
.progress { padding-left: 1.2rem; }
.added { color: var(--ok); }
.removed { color: var(--bad); }
@media (max-width: 760px) { .type-grid { grid-template-columns: minmax(0, 1fr); } .type-actions { margin-left: 0; } }
</style>
