<script setup lang="ts">
import type { StoredType } from './wire';
defineProps<{ items: StoredType[]; open: (name: string, version: string) => void }>();
const groups = (item: StoredType) => {
  const result = new Map<string, typeof item.reports>();
  for (const report of item.reports) {
    const key = `${report.case.repo}/${report.case.language}/${report.case.suite}/${report.case.case_id}`;
    result.set(key, [...(result.get(key) ?? []), report]);
  }
  return [...result.entries()].map(([key, reports]) => ({ key, reports }));
};
</script>
<template>
  <section>
    <h1>Evidence report</h1>
    <article v-for="item in items" :key="item.pin.digest">
      <h2><button @click="open(item.pin.key.name, item.pin.key.version)">{{ item.pin.key.name }} · {{ item.pin.key.version }}</button></h2>
      <section v-for="group in groups(item)" :key="group.key">
        <h3>{{ group.reports[0].case.repo }} / {{ group.reports[0].case.language }} / {{ group.reports[0].case.suite }} / {{ group.reports[0].case.case_id }}</h3>
        <p v-for="report in group.reports" :key="`${group.key}/${report.commit}`">{{ report.command }} · {{ report.outcome }} · <a :href="report.repo_url">{{ report.repo_url }}</a> · <code>{{ report.commit }}</code></p>
      </section>
    </article>
  </section>
</template>
