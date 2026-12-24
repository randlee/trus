<script setup lang="ts">
import { ref } from 'vue';
const emit=defineEmits<{submit:[name:string,password:string];signout:[]}>();
defineProps<{signedIn:string}>(); const name=ref(''),password=ref('');
</script>
<template><form @submit.prevent="emit('submit',name,password)"><label>Agent <input v-model="name" autocomplete="username"></label><label>Password <input v-model="password" type="password" autocomplete="current-password"></label><button>Sign in</button></form><button v-if="signedIn" @click="emit('signout')">Sign out {{signedIn}}</button></template>
