<script setup lang="ts">
import { computed, ref } from 'vue';
import { readable } from './state';
import { samePin, type SessionInfo, type StoredType, type TypeSummary } from './wire';

const props = defineProps<{ item: StoredType; summary: TypeSummary; session?: SessionInfo; busy: boolean; write: { comment: (text: string) => Promise<boolean>; decision: (action: 'reject' | 'withdraw', reason: string) => Promise<boolean> } }>();
const comment = ref(''), reason = ref('');
const activeRejection = computed(() => props.summary.current_rejection && samePin(props.summary.current_rejection.pin, props.item.pin) ? props.summary.current_rejection : null);
const current = (entry: NonNullable<StoredType['discussion']>[number]) => samePin(entry.pin, props.item.pin);
async function sendComment() {
  const text = comment.value;
  if (text.trim() && props.session && !props.busy && await props.write.comment(text) && comment.value === text) comment.value = '';
}
async function decide(action: 'reject' | 'withdraw') {
  const text = reason.value;
  if (text.trim() && props.session && !props.busy && await props.write.decision(action, text) && reason.value === text) reason.value = '';
}
</script>
<template>
  <section aria-label="Discussion"><h2>Discussion</h2>
    <p v-if="activeRejection" class="type-notice discussion-note">Active rejection: {{ activeRejection.text }}</p>
    <ol><li v-for="entry in item.discussion ?? []" :key="entry.sequence">
      <p class="discussion-note">{{ entry.kind === 'rejected' ? 'Rejected' : entry.kind === 'withdrawal' ? 'Withdrawal' : 'Comment' }} · {{ entry.text }}</p>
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
