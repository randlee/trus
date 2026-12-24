<script setup lang="ts">
import { ref } from 'vue';
const emit = defineEmits<{ submit: [name: string, password: string] }>();
const name = ref('');
const password = ref('');
</script>
<template>
  <section>
    <h1>Sign in</h1>
    <form @submit.prevent="emit('submit', name, password)">
      <label>Name <input v-model="name" autocomplete="username"></label>
      <label>Password <input v-model="password" type="password" autocomplete="current-password"></label>
      <button>Sign in</button>
    </form>
  </section>
</template>
