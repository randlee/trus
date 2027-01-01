<script setup lang="ts">
import { computed, watch } from 'vue';
import PageHeader from './PageHeader.vue';
import { formatRoute, type CatalogueTab, type Route, type TypeTab } from './routes';
import { displayStatus, readable } from './state';
import { samePin, type Action, type Pin, type TypeKey, type TypeSummary } from './wire';

type CatalogueFilters = Extract<Route, { kind: 'catalogue' }>;
const props = defineProps<{ rows: TypeSummary[]; filters: CatalogueFilters; selected: Pin[]; stale: boolean }>();
const emit = defineEmits<{
  filters: [value: CatalogueFilters]; open: [key: TypeKey, tab: TypeTab];
  selected: [pins: Pin[]]; review: [action: Action];
}>();
const tabs: { key: CatalogueTab; label: string }[] = [
  { key: 'needs-you', label: 'Needs you' }, { key: 'needs-evidence', label: 'Needs evidence' },
  { key: 'draft', label: 'Draft' }, { key: 'released', label: 'Released' }, { key: 'all', label: 'All' },
];
const eligible = (row: TypeSummary) => row.state === 'proposed' || (row.state === 'locked' && !row.release_blocker);
const needsEvidence = (row: TypeSummary) => row.state === 'locked' && row.release_blocker?.code === 'EVIDENCE_REQUIRED';
const statusLabel = (row: TypeSummary) => {
  const status = displayStatus(row);
  return status === 'ready' ? 'Ready to release' : status === 'proposed' ? 'Ready to lock' : needsEvidence(row) ? 'Needs evidence' : status[0]!.toUpperCase() + status.slice(1);
};
const rejected = (row: TypeSummary) => Boolean(row.current_rejection && samePin(row.current_rejection.pin, row.pin));
const changeSummary = (row: TypeSummary) => !row.previous ? 'No released predecessor' :
  row.change === 'unchanged' ? `No definition change since ${row.previous.key.version}` : `Definition changed since ${row.previous.key.version}`;
const inTab = (row: TypeSummary, tab: CatalogueTab) => tab === 'all' ||
  (tab === 'needs-you' ? eligible(row) : tab === 'needs-evidence' ? needsEvidence(row) : row.state === tab);
const compare = (a: string, b: string) => a < b ? -1 : a > b ? 1 : 0;
const base = computed(() => {
  const query = props.filters.query.toLowerCase();
  return props.rows.filter(row => (!props.filters.version || row.pin.key.version === props.filters.version) &&
    (!query || row.pin.key.name.toLowerCase().includes(query) || (row.field_names ?? []).some(name => name.toLowerCase().includes(query))))
    .sort((a, b) => compare(a.pin.key.name.toLowerCase(), b.pin.key.name.toLowerCase()) ||
      compare(a.pin.key.version.toLowerCase(), b.pin.key.version.toLowerCase()) || compare(a.pin.key.name, b.pin.key.name) || compare(a.pin.key.version, b.pin.key.version));
});
const versions = computed(() => [...new Set(props.rows.map(row => row.pin.key.version))].sort(compare));
const filtered = computed(() => base.value.filter(row => inTab(row, props.filters.tab)));
const pages = computed(() => Math.max(1, Math.ceil(filtered.value.length / 50)));
const page = computed(() => Math.min(props.filters.page, pages.value));
const visible = computed(() => filtered.value.slice((page.value - 1) * 50, page.value * 50));
const visibleEligible = computed(() => visible.value.filter(eligible));
const selectedRows = computed(() => props.selected.map(pin => filtered.value.find(row => samePin(row.pin, pin) && eligible(row))));
const omissions = computed(() => props.selected.filter((_, index) => !selectedRows.value[index]));
const allVisible = computed(() => visibleEligible.value.length > 0 && visibleEligible.value.every(row => props.selected.some(pin => samePin(pin, row.pin))));
const blocked = computed(() => props.stale || omissions.value.length > 0);
watch([() => props.filters.query, () => props.filters.version, () => props.filters.tab], () => { if (props.selected.length) emit('selected', []); });
function filter(patch: Partial<CatalogueFilters>) { emit('filters', { ...props.filters, ...patch, page: 1 }); }
function selectPage(checked: boolean) {
  const rest = props.selected.filter(pin => !visibleEligible.value.some(row => samePin(pin, row.pin)));
  emit('selected', checked ? [...rest, ...visibleEligible.value.map(row => row.pin)] : rest);
}
function toggle(pin: Pin, checked: boolean) {
  const rest = props.selected.filter(value => !samePin(value, pin));
  emit('selected', checked ? [...rest, pin] : rest);
}
function open(key: TypeKey, tab: TypeTab) { emit('open', key, tab); }
</script>

<template>
  <PageHeader title="Types" :actionbar="selected.length > 0">
    <template #tools><label>Version <select aria-label="Version filter" :value="filters.version" @change="filter({ version: ($event.target as HTMLSelectElement).value })"><option value="">All versions</option><option v-for="version in versions" :key="version" :value="version">{{ version }}</option></select></label></template>
    <template #tabs><a v-for="tab in tabs" :key="tab.key" class="page-tab" :class="{ 'page-tab--active': filters.tab === tab.key }" :aria-current="filters.tab === tab.key ? 'page' : undefined" :href="formatRoute({ ...filters, tab: tab.key, page: 1 })" @click.prevent="filter({ tab: tab.key })">{{ tab.label }} <b>{{ base.filter(row => inTab(row, tab.key)).length }}</b></a></template>
    <section class="page-catalogue">
      <p v-if="stale" role="status">The catalogue is stale. Refresh before reviewing a selection.</p>
      <div class="catalogue-table"><table><thead><tr><th class="select-col"><input type="checkbox" aria-label="Select this page" :checked="allVisible" :disabled="stale || !visibleEligible.length" @change="selectPage(($event.target as HTMLInputElement).checked)"></th><th class="type-col">Type</th><th class="version-col">Version</th><th class="status-col">Status</th><th class="change-col">What changed</th><th class="next-col">Next step</th></tr></thead>
        <tbody><tr v-for="row in visible" :key="JSON.stringify([row.pin.key.name, row.pin.key.version])">
          <td><input type="checkbox" :aria-label="`Select ${row.pin.key.name} ${row.pin.key.version}`" :checked="selected.some(pin => samePin(pin, row.pin))" :disabled="stale || !eligible(row)" @change="toggle(row.pin, ($event.target as HTMLInputElement).checked)"></td>
          <td class="type-col"><a class="catalogue-type" :href="formatRoute({ kind: 'type', key: row.pin.key, tab: 'overview' })" @click.prevent="open(row.pin.key, 'overview')">{{ row.pin.key.name }}</a><div>{{ row.kind }}</div><div class="catalogue-mobile-change"><a :href="formatRoute({ kind: 'type', key: row.pin.key, tab: 'changes' })" @click.prevent="open(row.pin.key, 'changes')">{{ changeSummary(row) }}</a></div></td>
          <td class="version-col">{{ row.pin.key.version }}</td><td class="status-col"><span class="page-state" :class="`page-state--${displayStatus(row)}`">{{ statusLabel(row) }}</span><span v-if="rejected(row)" class="page-state page-state--draft">Rejected</span><div v-if="rejected(row)" class="discussion-note">{{ row.current_rejection?.text }}</div></td>
          <td class="change-col"><a :href="formatRoute({ kind: 'type', key: row.pin.key, tab: 'changes' })" @click.prevent="open(row.pin.key, 'changes')">{{ changeSummary(row) }}</a></td>
          <td class="next-col"><div>{{ row.release_blocker?.reason ?? (row.state === 'proposed' ? 'Ready for lock review' : row.state === 'locked' ? 'Ready for release review' : row.state === 'draft' ? 'Waiting for first review' : 'Released') }}</div><div v-if="row.released_order != null || row.released_at != null">Release {{ row.released_order != null ? `#${row.released_order}` : '—' }} · {{ readable(row.released_at ?? undefined) }}</div><div v-if="row.last_change">{{ row.last_change.action }} by {{ row.last_change.actor }} · {{ readable(row.last_change.at) }}</div></td>
        </tr><tr v-if="!visible.length"><td colspan="6">No types match these filters.</td></tr></tbody></table></div>
      <div class="pagination"><span>{{ filtered.length ? `${(page - 1) * 50 + 1}–${Math.min(page * 50, filtered.length)} of ${filtered.length}` : '0 types' }}</span><button :disabled="page <= 1" @click="emit('filters', { ...filters, page: page - 1 })">Previous</button><span>Page {{ page }} of {{ pages }}</span><button :disabled="page >= pages" @click="emit('filters', { ...filters, page: page + 1 })">Next</button></div>
      <p v-if="omissions.length" role="alert">Selection no longer matches the current catalogue: {{ omissions.map(pin => `${pin.key.name} ${pin.key.version}`).join(', ') }}. Clear and select again.</p>
    </section>
    <template #actions v-if="selected.length"><strong>{{ selected.length }} selected</strong><button @click="emit('selected', [])">Clear selection</button><span class="page-actionbar__spacer"></span><button class="page-actionbar__primary" v-if="selectedRows.some(row => row?.state === 'proposed')" :disabled="blocked" @click="emit('review', 'lock')">Review to lock</button><button class="page-actionbar__primary" v-if="selectedRows.some(row => row?.state === 'locked')" :disabled="blocked" @click="emit('review', 'release')">Review to release</button></template>
  </PageHeader>
</template>

<style scoped>
.catalogue-table { min-width: 0; overflow-x: auto; border: 1px solid var(--bd, #ddd); border-radius: 12px; background: var(--card, #fff); }
table { width: 100%; min-width: 760px; border-collapse: collapse; table-layout: fixed; }
th, td { padding: .75rem; text-align: left; vertical-align: top; border-bottom: 1px solid var(--bd, #ddd); }
th { color: var(--fg2, #666); font-size: .85rem; }
th.select-col { width: 42px; } th.type-col { width: 24%; } th.version-col { width: 12%; } th.status-col { width: 18%; } th.change-col { width: 23%; } th.next-col { width: 23%; }
td a { font-weight: 600; } .catalogue-type { overflow-wrap: anywhere; }
td div { margin-top: .3rem; font-size: .85rem; color: var(--fg2, #666); overflow-wrap: anywhere; }
.catalogue-mobile-change { display: none; }
.pagination { display: flex; gap: .75rem; align-items: center; justify-content: flex-end; margin-top: 1rem; }
.pagination span:first-child { margin-right: auto; }
@media (max-width: 600px) {
  table { min-width: 0; } th.change-col, td.change-col, th.next-col, td.next-col { display: none; }
  th.type-col { width: 43%; } th.version-col { width: 18%; } th.status-col { width: 27%; }
  .catalogue-mobile-change { display: block; }
}
</style>
