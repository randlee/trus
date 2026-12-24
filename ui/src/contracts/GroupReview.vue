<script setup lang="ts">
import type { GroupReview as Review } from './wire';
defineProps<{review:Review|null}>();
</script>
<template><section v-if="review"><h2>Group review</h2><ul><li v-for="x in review.group.selection" :key="x.pin.digest">Selected {{x.pin.key.name}} {{x.pin.key.version}}</li><li v-for="x in review.omitted" :key="x.key.name">Omitted {{x.key.name}}: {{x.reason}}</li></ul></section></template>
