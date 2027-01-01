<script setup lang="ts">
import { computed, ref } from 'vue';
import { readable } from './state';
import { samePin, type SessionInfo, type StoredType, type TypeSummary } from './wire';

const props = defineProps<{ item: StoredType; summary: TypeSummary; session?: SessionInfo; busy: boolean; write: { comment: (text: string) => Promise<boolean>; decision: (action: 'reject' | 'withdraw', reason: string) => Promise<boolean> } }>();
const draft = ref('');
const activeRejection = computed(() => props.summary.current_rejection && samePin(props.summary.current_rejection.pin, props.item.pin) ? props.summary.current_rejection : null);
const eligibleDecision = computed(() => props.item.state === 'proposed' && !activeRejection.value ? 'reject' : props.item.state === 'draft' && activeRejection.value ? 'withdraw' : null);
const current = (entry: NonNullable<StoredType['discussion']>[number]) => samePin(entry.pin, props.item.pin);
async function send(action: 'comment' | 'reject' | 'withdraw') {
  const text = draft.value;
  if (!text.trim() || !props.session || props.busy) return;
  const eligible = action === 'comment' || action === eligibleDecision.value;
  if (eligible && await (action === 'comment' ? props.write.comment(text) : props.write.decision(action, text)) && draft.value === text) draft.value = '';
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
    <div v-if="session" class="discussion-composer"><label for="discussion-draft">Comment, rejection reason, or withdrawal reason</label><textarea id="discussion-draft" v-model="draft" rows="10"></textarea>
      <div class="discussion-composer__actions"><button type="button" :disabled="busy || !draft.trim()" @click="send('comment')">Comment</button>
        <button v-if="eligibleDecision === 'reject'" type="button" :disabled="busy || !draft.trim()" @click="send('reject')">Reject proposal</button>
        <button v-else-if="eligibleDecision === 'withdraw'" type="button" :disabled="busy || !draft.trim()" @click="send('withdraw')">Withdraw rejection</button></div>
    </div>
  </section>
</template>
<style scoped>
.discussion-composer { display: grid; gap: .5rem; }
.discussion-composer textarea { box-sizing: border-box; width: 100%; height: 10lh; font: inherit; resize: vertical; }
.discussion-composer__actions { display: flex; flex-wrap: wrap; gap: .5rem; }
@media (max-width: 600px) { .discussion-composer textarea { height: 6lh; } }
</style>
