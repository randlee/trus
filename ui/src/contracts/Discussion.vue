<script setup lang="ts">
import { computed, ref } from 'vue';
import { readable } from './state';
import { samePin, type SessionInfo, type StoredType, type TypeSummary } from './wire';

const props = defineProps<{ item: StoredType; summary: TypeSummary; session?: SessionInfo; busy: boolean }>();
const emit = defineEmits<{ comment: [text: string]; decision: [action: 'reject' | 'withdraw', reason: string] }>();
const comment = ref(''), reason = ref('');
const entries = computed(() => props.item.discussion ?? []);
const activeRejection = computed(() => props.summary.current_rejection && samePin(props.summary.current_rejection.pin, props.item.pin) ? props.summary.current_rejection : null);
const current = (entry: NonNullable<StoredType['discussion']>[number]) => samePin(entry.pin, props.item.pin);
function sendComment() { const text = comment.value; if (text.trim() && props.session && !props.busy) emit('comment', text); }
function decide(action: 'reject' | 'withdraw') { if (reason.value.trim() && props.session && !props.busy) emit('decision', action, reason.value); }
</script>
<template>
  <section aria-label="Discussion"><h2>Discussion</h2>
    <p v-if="activeRejection" class="type-notice">Active rejection: {{ activeRejection.text }}</p>
    <ol><li v-for="entry in entries" :key="entry.sequence">
      <p>{{ entry.kind === 'rejected' ? 'Rejected' : entry.kind === 'withdrawal' ? 'Withdrawal' : 'Comment' }} · {{ entry.text }}</p>
      <p>{{ entry.author.attribution === 'session' ? 'Signed in' : 'Submitted identity' }}: {{ entry.author.name }} · {{ readable(entry.at) }}</p>
      <p v-if="!current(entry)">Earlier pin: {{ entry.pin.key.name }} · {{ entry.pin.key.version }} ({{ entry.pin.digest }})</p>
    </li></ol>
    <form v-if="session" @submit.prevent="sendComment"><label>Comment <textarea v-model="comment" required></textarea></label><button :disabled="busy || !comment.trim()">Add comment</button></form>
    <form v-if="session && (item.state === 'proposed' || (item.state === 'draft' && activeRejection))" @submit.prevent="decide(activeRejection ? 'withdraw' : 'reject')">
      <label>{{ activeRejection ? 'Withdrawal reason' : 'Rejection reason' }} <textarea v-model="reason" required></textarea></label>
      <button :disabled="busy || !reason.trim()">{{ activeRejection ? 'Withdraw rejection' : 'Reject proposal' }}</button>
    </form>
  </section>
</template>
