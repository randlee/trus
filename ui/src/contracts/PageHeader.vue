<script setup lang="ts">
defineProps<{ title: string; actionbar: boolean }>();
</script>

<template>
  <div class="page-shell" :class="{ 'page-shell--with-actions': actionbar }">
    <header class="page-header">
      <div class="page-header__top">
        <h1 class="page-header__title">{{ title }}</h1>
        <div v-if="$slots.search" class="page-header__search"><slot name="search" /></div>
        <div v-if="$slots.tools" class="page-header__tools"><slot name="tools" /></div>
      </div>
      <nav v-if="$slots.tabs" class="page-header__tabs" aria-label="Page sections"><slot name="tabs" /></nav>
    </header>
    <main class="page-content"><slot /></main>
    <footer v-if="actionbar && $slots.actions" class="page-actionbar"><div class="page-actionbar__inner"><slot name="actions" /></div></footer>
  </div>
</template>
