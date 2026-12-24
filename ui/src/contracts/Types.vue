<script setup lang="ts">
import type { TypeSummary } from './wire';
defineProps<{items:TypeSummary[];open:(name:string,version:string)=>void}>();
</script>
<template><section><h1>Types</h1><ul><li v-for="x in items" :key="x.pin.digest"><button @click="open(x.pin.key.name,x.pin.key.version)">{{x.pin.key.name}} {{x.pin.key.version}}</button> — {{x.kind}} — {{x.state}}</li></ul></section></template>
