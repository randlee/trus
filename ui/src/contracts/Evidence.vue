<script setup lang="ts">
import type { StoredType } from './wire';
defineProps<{items:StoredType[]}>();
</script>
<template><section><h1>Evidence report</h1><article v-for="t in items" :key="t.pin.digest"><h2>{{t.pin.key.name}} {{t.pin.key.version}}</h2><p v-for="r in t.reports" :key="r.case.repo+r.case.case_id">{{r.case.repo}} · {{r.case.language}} · {{r.case.case_id}} · {{r.outcome}} · {{r.repo_url}} · {{r.commit}}</p></article></section></template>
