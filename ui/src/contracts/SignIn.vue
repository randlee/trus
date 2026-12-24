<script setup lang="ts">
import { ref } from 'vue';
const emit = defineEmits<{ submit: [name: string, password: string]; signout: [] }>();
defineProps<{ signedIn: string }>();
const name = ref('');
const password = ref('');
</script>
<template>
  <section>
    <h1>Sign in</h1>
    <form @submit.prevent="emit('submit', name, password)">
      <label>Person <input v-model="name" autocomplete="username"></label>
      <label>Password <input v-model="password" type="password" autocomplete="current-password"></label>
      <button>Sign in</button>
    </form>
    <button v-if="signedIn" @click="emit('signout')">Sign out {{ signedIn }}</button>
  </section>
</template>
