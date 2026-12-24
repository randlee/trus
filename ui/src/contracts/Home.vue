<script setup lang="ts">
import type { TypeSummary } from './wire';
defineProps<{items:TypeSummary[]; selected:string[]; toggle:(pin:string)=>void; open:(name:string,version:string)=>void}>();
defineEmits<{filter:[value:string]}>();
</script>
<template><section><h1>Type releases</h1><p>Drafts: {{items.filter(x=>x.state==='draft').length}}</p><label>Version <input aria-label="Version filter" @input="$emit('filter', ($event.target as HTMLInputElement).value)"></label><table><thead><tr><th>Type</th><th>Status</th><th>Before</th><th>After</th><th>Select</th></tr></thead><tbody><tr v-for="x in items" :key="x.pin.digest"><td><button @click="open(x.pin.key.name,x.pin.key.version)">{{x.pin.key.name}} {{x.pin.key.version}}</button></td><td>{{x.state}}</td><td>{{x.before}}</td><td>{{x.after}}</td><td><input type="checkbox" :aria-label="`Select ${x.pin.key.name}`" :checked="selected.includes(x.pin.digest)" @change="toggle(x.pin.digest)"></td></tr></tbody></table></section></template>
