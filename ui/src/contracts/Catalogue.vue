<script setup lang="ts">
import { computed, watch } from 'vue';
import PageHeader from './PageHeader.vue';
import { formatRoute, type CatalogueTab, type Route, type TypeTab } from './routes';
import { displayStatus, readable } from './state';
import type { Action, Pin, TypeKey, TypeSummary } from './wire';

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
const samePin = (a: Pin, b: Pin) => a.key.name === b.key.name && a.key.version === b.key.version && a.digest === b.digest;
const eligible = (row: TypeSummary) => row.state === 'proposed' || (row.state === 'locked' && !row.release_blocker);
const inTab = (row: TypeSummary, tab: CatalogueTab) => tab === 'all' ||
  (tab === 'needs-you' ? eligible(row) : tab === 'needs-evidence' ? row.state === 'locked' && !!row.release_blocker : row.state === tab);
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
watch([pages, () => props.filters.page], () => { if (props.filters.page > pages.value) emit('filters', { ...props.filters, page: pages.value }); }, { immediate: true });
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
  <PageHeader title="Types">
    <template #search><label>Find a type or field <input aria-label="Find a type or field" type="search" :value="filters.query" @input="filter({ query: ($event.target as HTMLInputElement).value })"></label></template>
    <template #tools><label>Version <select aria-label="Version filter" :value="filters.version" @change="filter({ version: ($event.target as HTMLSelectElement).value })"><option value="">All versions</option><option v-for="version in versions" :key="version" :value="version">{{ version }}</option></select></label></template>
    <template #tabs><a v-for="tab in tabs" :key="tab.key" class="page-tab" :class="{ 'page-tab--active': filters.tab === tab.key }" :aria-current="filters.tab === tab.key ? 'page' : undefined" :href="formatRoute({ ...filters, tab: tab.key, page: 1 })" @click.prevent="filter({ tab: tab.key })">{{ tab.label }} <b>{{ base.filter(row => inTab(row, tab.key)).length }}</b></a></template>
    <section class="page-catalogue">
      <p v-if="stale" role="status">The catalogue is stale. Refresh before reviewing a selection.</p>
      <div class="catalogue-table"><table><thead><tr><th><input type="checkbox" aria-label="Select this page" :checked="allVisible" :disabled="stale || !visibleEligible.length" @change="selectPage(($event.target as HTMLInputElement).checked)"></th><th>Type</th><th>Version</th><th>Status</th><th>What changed</th><th>Next step</th></tr></thead>
        <tbody><tr v-for="row in visible" :key="JSON.stringify([row.pin.key.name, row.pin.key.version])">
          <td><input type="checkbox" :aria-label="`Select ${row.pin.key.name} ${row.pin.key.version}`" :checked="selected.some(pin => samePin(pin, row.pin))" :disabled="stale || !eligible(row)" @change="toggle(row.pin, ($event.target as HTMLInputElement).checked)"></td>
          <td><a :href="formatRoute({ kind: 'type', key: row.pin.key, tab: 'overview' })" @click.prevent="open(row.pin.key, 'overview')">{{ row.pin.key.name }}</a><div>{{ row.kind }}</div></td>
          <td>{{ row.pin.key.version }}</td><td><span class="page-state" :class="`page-state--${displayStatus(row)}`">{{ displayStatus(row) === 'ready' ? 'Ready to release' : displayStatus(row) }}</span></td>
          <td><a :href="formatRoute({ kind: 'type', key: row.pin.key, tab: 'changes' })" @click.prevent="open(row.pin.key, 'changes')">{{ row.change }}<template v-if="row.previous"> from {{ row.previous.key.version }}</template></a><div>{{ row.before ?? '—' }} → {{ row.after }}</div><div v-if="row.field_names?.length">Fields: <template v-for="(field, index) in row.field_names" :key="field"><span v-if="index">, </span><a :href="formatRoute({ kind: 'type', key: row.pin.key, tab: 'changes' })" @click.prevent="open(row.pin.key, 'changes')">{{ field }}</a></template></div></td>
          <td><div>{{ row.release_blocker?.reason ?? (row.state === 'proposed' ? 'Ready for lock review' : row.state === 'locked' ? 'Ready for release review' : row.state === 'draft' ? 'Waiting for first review' : 'Released') }}</div><div v-if="row.released_order != null || row.released_at != null">Release {{ row.released_order != null ? `#${row.released_order}` : '—' }} · {{ readable(row.released_at ?? undefined) }}</div><div v-if="row.last_change">{{ row.last_change.action }} by {{ row.last_change.actor }} · {{ readable(row.last_change.at) }}</div></td>
        </tr><tr v-if="!visible.length"><td colspan="6">No types match these filters.</td></tr></tbody></table></div>
      <div class="pagination"><span>{{ filtered.length ? `${(page - 1) * 50 + 1}–${Math.min(page * 50, filtered.length)} of ${filtered.length}` : '0 types' }}</span><button :disabled="page <= 1" @click="emit('filters', { ...filters, page: page - 1 })">Previous</button><span>Page {{ page }} of {{ pages }}</span><button :disabled="page >= pages" @click="emit('filters', { ...filters, page: page + 1 })">Next</button></div>
      <p v-if="omissions.length" role="alert">Selection no longer matches the current catalogue: {{ omissions.map(pin => `${pin.key.name} ${pin.key.version}`).join(', ') }}. Clear and select again.</p>
    </section>
    <template #actions><strong>{{ selected.length }} selected</strong><button :disabled="!selected.length" @click="emit('selected', [])">Clear selection</button><button v-if="selectedRows.some(row => row?.state === 'proposed')" :disabled="blocked" @click="emit('review', 'lock')">Review to lock</button><button v-if="selectedRows.some(row => row?.state === 'locked')" :disabled="blocked" @click="emit('review', 'release')">Review to release</button></template>
  </PageHeader>
</template>

<style scoped>
.catalogue-table { overflow-x: auto; border: 1px solid var(--bd, #ddd); border-radius: 12px; background: var(--card, #fff); }
table { width: 100%; border-collapse: collapse; }
th, td { padding: .75rem; text-align: left; vertical-align: top; border-bottom: 1px solid var(--bd, #ddd); }
th { color: var(--fg2, #666); font-size: .85rem; }
td a { font-weight: 600; }
td div { margin-top: .3rem; font-size: .85rem; color: var(--fg2, #666); }
.pagination { display: flex; gap: .75rem; align-items: center; justify-content: flex-end; margin-top: 1rem; }
.pagination span:first-child { margin-right: auto; }
</style>
