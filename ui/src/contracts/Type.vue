<script setup lang="ts">
import type { Action, StoredType, TypeSummary } from './wire';
import { displayStatus, evidenceCases, readable } from './state';
defineProps<{ item: StoredType | null; summary: TypeSummary | null; previous: StoredType | null; open: (name: string, version: string) => void }>();
const emit = defineEmits<{ review: [action: Action, keys: { name: string; version: string }[]]; evidence: [] }>();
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
  <section v-if="item && summary">
    <h1>{{ item.pin.key.name }} · {{ item.pin.key.version }}</h1>
    <p>Kind: {{ item.definition.kind }} · Status: <span role="status" class="status" :class="{ good: displayStatus(summary) === 'ready' || item.state === 'released', bad: item.state === 'draft' }">{{ displayStatus(summary) === 'ready' ? 'Ready to release' : displayStatus(summary) }}</span></p>
    <p>Pin digest: <code>{{ item.pin.digest }}</code> · Lock ID: {{ item.lock_id ?? 'none' }} · Evidence digest: {{ item.evidence_digest }}</p>
    <p>Release status: {{ summary.release_blocker?.reason ?? 'No blocker' }}</p>
    <div class="actions" v-if="item.state !== 'draft'">
      <button v-if="item.state === 'proposed'" @click="emit('review', 'lock', [item.pin.key])">Lock</button>
      <button v-if="item.state === 'locked'" @click="emit('review', 'unlock', [item.pin.key])">Unlock</button>
      <button v-if="item.state === 'locked'" :disabled="Boolean(summary.release_blocker)" @click="emit('review', 'release', [item.pin.key])">Release</button>
    </div>
    <section id="changes">
      <h2>Changes</h2>
      <p>Change: {{ summary.change }}</p>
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
    </section>
    <section id="schema"><h2>Schema check</h2><p>{{ item.schema_match.outcome }} · {{ item.schema_match.command }}</p><p>Model SHA-256: <code>{{ item.schema_match.model_hash }}</code> · Schema SHA-256: <code>{{ item.schema_match.schema_hash }}</code></p>
      <h3>JSON Schema</h3><pre>{{ item.definition.schema }}</pre>
      <h3>Submitted model</h3><pre>{{ item.definition.model }}</pre>
      <h3 v-if="item.definition.layout != null">Stored layout</h3><pre v-if="item.definition.layout != null">{{ pretty(item.definition.layout) }}</pre>
      <h3 v-if="item.definition.enum_text != null">Stored enum text</h3><pre v-if="item.definition.enum_text != null">{{ pretty(item.definition.enum_text) }}</pre>
    </section>
    <section id="renderings"><h2>Renderings</h2><article v-for="(value, language) in item.definition.renderings" :key="language"><h3>{{ language }}</h3><pre>{{ value }}</pre></article></section>
    <section id="samples"><h2>Sourced samples</h2><article v-for="sample in item.definition.samples" :key="sample.id"><h3>{{ sample.id }}</h3><p>Source: {{ sample.source }} · Valid: {{ sample.valid }}</p><pre>{{ sample.input }} → {{ sample.expected ?? 'No expected value' }}</pre></article></section>
    <section id="evidence">
      <h2>Evidence</h2>
      <button @click="emit('evidence')">Open evidence report</button>
      <article v-for="group in evidenceCases(item)" :key="group.id">
        <h3>{{ group.key.repo }} / {{ group.key.language }} / {{ group.key.suite }} / {{ group.key.case_id }}</h3>
        <p v-if="!group.report" role="status" class="status bad">Missing</p>
        <div v-if="group.report">
          <p><span role="status" class="status" :class="{ good: group.report.outcome === 'pass', bad: group.report.outcome === 'fail' }">{{ group.report.outcome }}</span> · {{ group.report.command }} · <a :href="group.report.repo_url">{{ group.report.repo_url }}</a> · <code>{{ group.report.commit }}</code></p>
          <ul>
            <li v-for="artifact in group.report.artifacts" :key="`${artifact.path}/${artifact.digest}`">
              {{ artifact.path }} · <code>{{ artifact.digest }}</code>
            </li>
          </ul>
        </div>
      </article>
    </section>
    <section id="signoffs"><h2>Sign-offs</h2><article v-for="sign in item.sign_offs" :key="`${sign.stage}/${sign.reviewer}`"><h3>{{ sign.stage === 'first' ? 'First review' : 'QA review' }}</h3><p>Submitted by {{ sign.reviewer }} · {{ sign.outcome }} · {{ readable(sign.at) }}</p><p>{{ sign.notes }}</p><p v-if="sign.evidence_digest">Evidence digest: <code>{{ sign.evidence_digest }}</code></p></article></section>
    <section id="references"><h2>References</h2><p>Used by: <span v-if="!item.used_by.length">none</span><button v-for="pin in item.used_by" :key="pin.digest" @click="open(pin.key.name, pin.key.version)">{{ pin.key.name }} · {{ pin.key.version }}</button></p><p>Uses: <span v-if="!item.definition.references.length">none</span><button v-for="key in item.definition.references" :key="`${key.name}/${key.version}`" @click="open(key.name, key.version)">{{ key.name }} · {{ key.version }}</button></p></section>
    <section :id="`history-${item.pin.digest}`"><h2>History</h2><ol><li v-for="(entry, index) in item.history" :key="`${entry.at}/${entry.action}/${entry.actor}/${index}`">{{ entry.action }} · {{ entry.actor }} · {{ readable(entry.at) }}</li></ol></section>
  </section>
</template>
<style scoped>
.added { color: #267044; }
.removed { color: #9b2c2c; }
</style>
