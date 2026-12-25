<script setup lang="ts">
import { computed } from 'vue';
import Evidence from './Evidence.vue';
import type { TypeTab } from './routes';
import { compareFields, projectFields, type SchemaField } from './schemaFields';
import type { Action, StoredType, TypeSummary } from './wire';
import { displayStatus, readable } from './state';

const props = defineProps<{ item: StoredType | null; summary: TypeSummary | null; previous: StoredType | null; open: (name: string, version: string) => void; tab?: TypeTab; language?: string }>();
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
const fieldFacts = (field: SchemaField) => [field.type, field.required ? 'required' : 'optional',
  Object.keys(field.limits).length ? JSON.stringify(field.limits) : '', field.description].filter(Boolean).join(' · ');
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
    <h1>{{ item.pin.key.name }} · {{ item.pin.key.version }}</h1>
    <p>Kind: {{ item.definition.kind }} · Status: <span role="status" class="status" :class="{ good: displayStatus(summary) === 'ready' || item.state === 'released', bad: item.state === 'draft' }">{{ displayStatus(summary) === 'ready' ? 'Ready to release' : displayStatus(summary) }}</span></p>
    <p>Pin digest: <code>{{ item.pin.digest }}</code> · Lock ID: {{ item.lock_id ?? 'none' }} · Evidence digest: {{ item.evidence_digest }}</p>
    <p>Release status: {{ summary.release_blocker?.reason ?? 'No blocker' }}</p>
    <div class="actions" v-if="item.state !== 'draft'">
      <button v-if="item.state === 'proposed'" @click="emit('review', 'lock', [item.pin.key])">Lock</button>
      <button v-if="item.state === 'locked'" @click="emit('review', 'unlock', [item.pin.key])">Unlock</button>
      <button v-if="item.state === 'locked'" :disabled="Boolean(summary.release_blocker)" @click="emit('review', 'release', [item.pin.key])">Release</button>
    </div>
    <nav v-if="tab !== undefined" class="page-header__tabs" aria-label="Type details">
      <button v-for="entry in tabs" :key="entry" class="page-tab" :class="{ 'page-tab--active': tab === entry }"
        :aria-current="tab === entry ? 'page' : undefined" @click="emit('tab', entry)">{{ entry[0]!.toUpperCase() + entry.slice(1) }}</button>
    </nav>
    <section v-if="show('overview')" id="fields">
      <h2>{{ item.definition.kind === 'enum' ? 'Values' : 'Fields' }}</h2>
      <p v-if="fields.status !== 'complete'" role="status">Schema fields {{ fields.status }}.</p>
      <table v-if="fields.rows.length"><thead><tr><th>Field</th><th>Type</th><th>Limits</th><th>Required</th><th>Description</th></tr></thead>
        <tbody><tr v-for="field in fields.rows" :key="field.pointer">
          <th scope="row"><code>{{ field.label }}</code></th><td>{{ field.type }}</td><td><code>{{ Object.keys(field.limits).length ? pretty(field.limits) : '—' }}</code></td>
          <td>{{ field.required ? 'Yes' : 'Optional' }}</td><td>{{ field.description ?? '—' }}</td>
        </tr></tbody>
      </table>
    </section>
    <section v-if="show('changes')" id="changes">
      <h2>Changes</h2>
      <p>Change: {{ summary.change }}</p>
      <p v-if="priorUnavailable" role="status">Previous version unavailable. Comparison unavailable.</p>
      <template v-else>
        <p v-if="!priorFields">First version. No previous definition.</p>
        <p v-else-if="priorFields.status !== 'complete' || fields.status !== 'complete'" role="status">Field comparison incomplete.</p>
        <p v-else-if="!changes.length">No projected fields changed.</p>
        <ul v-else aria-label="Field changes">
          <li v-for="change in changes" :key="change.after?.pointer ?? change.before?.pointer">
            <strong>{{ change.kind }} · {{ change.after?.label ?? change.before?.label }}</strong>
            <p v-if="change.before">Before · {{ fieldFacts(change.before) }}</p>
            <p v-if="change.after">After · {{ fieldFacts(change.after) }}</p>
          </li>
        </ul>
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
    <section v-if="tab === 'code'" id="code">
      <h2>Code</h2>
      <label>Source <select :value="language ?? 'python'" @change="emit('language', ($event.target as HTMLSelectElement).value)">
        <option v-for="source in sources" :key="source.id" :value="source.id">{{ source.name }}</option>
      </select></label>
      <pre v-if="source">{{ source.text }}</pre>
      <p v-else role="status">Source unavailable.</p>
    </section>
    <section v-if="show('overview')" id="schema"><h2>Schema check</h2><p>{{ item.schema_match.outcome }} · {{ item.schema_match.command }}</p><p>Model SHA-256: <code>{{ item.schema_match.model_hash }}</code> · Schema SHA-256: <code>{{ item.schema_match.schema_hash }}</code></p>
      <template v-if="tab === undefined"><h3>JSON Schema</h3><pre>{{ item.definition.schema }}</pre>
        <h3>Submitted model</h3><pre>{{ item.definition.model }}</pre></template>
      <h3 v-if="item.definition.layout != null">Stored layout</h3><pre v-if="item.definition.layout != null">{{ pretty(item.definition.layout) }}</pre>
      <h3 v-if="item.definition.enum_text != null">Stored enum text</h3><pre v-if="item.definition.enum_text != null">{{ pretty(item.definition.enum_text) }}</pre>
    </section>
    <section v-if="tab === undefined" id="renderings"><h2>Renderings</h2><article v-for="(value, language) in item.definition.renderings" :key="language"><h3>{{ language }}</h3><pre>{{ value }}</pre></article></section>
    <section v-if="show('overview')" id="samples"><h2>Sourced samples</h2><article v-for="sample in item.definition.samples" :key="sample.id"><h3>{{ sample.id }}</h3><p>Source: {{ sample.source }} · Valid: {{ sample.valid }}</p><pre>{{ sample.input }} → {{ sample.expected ?? 'No expected value' }}</pre></article></section>
    <section v-if="show('evidence')" id="evidence">
      <h2>Evidence</h2>
      <button v-if="tab === undefined" @click="emit('evidence')">Open evidence report</button>
      <Evidence :item="item" :open="open" embedded />
    </section>
    <section v-if="show('overview')" id="references"><h2>References</h2><p>Used by: <span v-if="!item.used_by.length">none</span><button v-for="pin in item.used_by" :key="pin.digest" @click="open(pin.key.name, pin.key.version)">{{ pin.key.name }} · {{ pin.key.version }}</button></p><p>Uses: <span v-if="!item.definition.references.length">none</span><button v-for="key in item.definition.references" :key="`${key.name}/${key.version}`" @click="open(key.name, key.version)">{{ key.name }} · {{ key.version }}</button></p></section>
    <section v-if="show('history')" :id="`history-${item.pin.digest}`"><h2>History</h2><ol><li v-for="(entry, index) in item.history" :key="`${entry.at}/${entry.action}/${entry.actor}/${index}`">{{ entry.action }} · {{ entry.actor }} · {{ readable(entry.at) }}</li></ol></section>
  </section>
</template>
<style scoped>
.added { color: #267044; }
.removed { color: #9b2c2c; }
</style>
