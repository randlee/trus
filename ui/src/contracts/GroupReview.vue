<script setup lang="ts">
import type { GroupReview as Review, StoredType } from './wire';
defineProps<{ review: Review | null; details: StoredType[]; confirm: () => void; signedIn: boolean }>();
</script>
<template>
  <section v-if="review" class="panel" aria-label="Group confirmation">
    <h2>Confirm {{ review.group.action }}</h2>
    <ul><li v-for="item in review.group.selection" :key="item.pin.digest">Selected {{ item.pin.key.name }} · {{ item.pin.key.version }}</li></ul>
    <h3 v-if="review.group.action === 'lock'">Current first sign-offs</h3>
    <article v-if="review.group.action === 'lock'" v-for="item in details" :key="item.pin.digest">
      <h4>{{ item.pin.key.name }} · {{ item.pin.key.version }}</h4>
      <p v-for="sign in item.sign_offs.filter(value => value.stage === 'first')" :key="`${item.pin.digest}/${sign.reviewer}`">{{ sign.reviewer }} · {{ sign.outcome }} · {{ sign.notes }} · {{ new Date(sign.at * 1000).toISOString() }}</p>
    </article>
    <ul><li v-for="omission in review.omitted" :key="`${omission.key.name}/${omission.key.version}/${omission.code}`">Omitted {{ omission.key.name }} · {{ omission.key.version }}: {{ omission.reason }}</li></ul>
    <p v-if="!signedIn">Sign in to confirm</p>
    <button :disabled="!review.group.selection.length || !signedIn" @click="confirm">Confirm {{ review.group.action }}</button>
  </section>
</template>
