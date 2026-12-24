<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import type { AppClient } from '@synaptic-canvas/runtime-ui';
import Home from './contracts/Home.vue'; import Types from './contracts/Types.vue'; import TypePage from './contracts/Type.vue'; import Evidence from './contracts/Evidence.vue'; import SignIn from './contracts/SignIn.vue'; import GroupReview from './contracts/GroupReview.vue';
import { createClient, TrusError } from './contracts/client'; import { clearSession, readSession, saveSession } from './contracts/state';
import type { GroupReview as Review, GroupRequest, SessionInfo, StoredType, TypeSummary } from './contracts/wire';
defineProps<{client:AppClient}>();
const api=createClient(); const page=ref('home'), items=ref<TypeSummary[]>([]), detail=ref<StoredType|null>(null), loaded=ref<StoredType[]>([]), selected=ref<string[]>([]), review=ref<Review|null>(null), session=ref<SessionInfo|undefined>(readSession()), error=ref(''), filter=ref('');
const visible=computed(()=>items.value.filter(x=>!filter.value || x.pin.key.version.includes(filter.value)));
async function load(){try{items.value=await api.list(filter.value||undefined); loaded.value=[]; for(const x of items.value){try{loaded.value.push(await api.show(x.pin.key));}catch{/* omit stale summary */}} error.value='';}catch(e){fail(e);}}
function fail(e:unknown){error.value=e instanceof Error?e.message:String(e);if(e instanceof TrusError&&e.code==='SESSION_REQUIRED'){session.value=undefined;clearSession();}}
function toggle(pin:string){selected.value=selected.value.includes(pin)?selected.value.filter(x=>x!==pin):[...selected.value,pin];}
async function open(name:string,version:string){try{detail.value=await api.show({name,version});page.value='type';error.value='';}catch(e){fail(e);}}
const eligible=computed(()=>visible.value.filter(x=>selected.value.includes(x.pin.digest)&&x.state!=='draft'));
function group(action:GroupRequest['action']):GroupRequest{return {action,selection:eligible.value.map(x=>({pin:x.pin,review_token:x.review_token}))};}
async function inspect(action:GroupRequest['action']){try{review.value=await api.review(group(action));page.value='home';error.value='';}catch(e){fail(e);}}
async function transition(action:GroupRequest['action']){try{await api.transition(group(action));review.value=null;selected.value=[];await load();}catch(e){fail(e);}}
async function signIn(name:string,password:string){try{session.value=await api.signIn({name,password});saveSession(session.value);error.value='';}catch(e){fail(e);}}
async function signOut(){try{await api.signOut();}catch(e){fail(e);}finally{session.value=undefined;clearSession();}}
onMounted(load);
</script>
<template><main><nav aria-label="Main"><button @click="page='home'">Home</button><button @click="page='types'">Types</button><button @click="page='evidence'">Evidence</button><button @click="page='signin'">Sign in</button><button @click="load">Refresh</button></nav><p v-if="error" role="alert">{{error}}</p><Home v-if="page==='home'" :items="visible" :selected="selected" :toggle="toggle" :open="open" @filter="filter=$event;load()"/><Types v-if="page==='types'" :items="visible" :open="open"/><TypePage v-if="page==='type'" :item="detail"/><Evidence v-if="page==='evidence'" :items="loaded"/><SignIn v-if="page==='signin'" :signed-in="session?.name||''" @submit="signIn" @signout="signOut"/><GroupReview :review="review"/><section v-if="page==='home'&&eligible.length"><button @click="inspect('lock')">Review lock</button><button @click="inspect('unlock')">Review unlock</button><button @click="inspect('release')">Review release</button><button :disabled="!review||!session" @click="transition(review!.group.action)">Confirm {{review?.group.action}}</button></section></main></template>
