<script setup lang="ts">
import { computed } from 'vue';
import hljs from 'highlight.js/lib/core';
import c from 'highlight.js/lib/languages/c';
import csharp from 'highlight.js/lib/languages/csharp';
import go from 'highlight.js/lib/languages/go';
import json from 'highlight.js/lib/languages/json';
import python from 'highlight.js/lib/languages/python';
import rust from 'highlight.js/lib/languages/rust';

const props = defineProps<{ code: string; language?: string }>();
const grammars = { c, csharp, go, json, python, rust } as const;
for (const [name, grammar] of Object.entries(grammars)) if (!hljs.getLanguage(name)) hljs.registerLanguage(name, grammar);
const aliases: Record<string, keyof typeof grammars> = { 'c-abi': 'c', 'c#': 'csharp', cs: 'csharp' };
const highlighted = computed(() => {
  const language = props.language?.trim().toLowerCase();
  if (!language) return null;
  const grammar = aliases[language] ?? (language in grammars ? language as keyof typeof grammars : undefined);
  return grammar ? hljs.highlight(props.code, { language: grammar, ignoreIllegals: true }).value : null;
});
</script>
<template>
  <pre class="code-block" tabindex="0"><code v-if="highlighted !== null" v-html="highlighted"></code><code v-else>{{ code }}</code></pre>
</template>
<style scoped>
.code-block { overflow: auto; }
.code-block :deep(.hljs-comment), .code-block :deep(.hljs-quote) { color: var(--fg2, #5b6675); }
.code-block :deep(.hljs-keyword), .code-block :deep(.hljs-selector-tag) { color: #a626a4; }
.code-block :deep(.hljs-string), .code-block :deep(.hljs-regexp) { color: #24723c; }
.code-block :deep(.hljs-number), .code-block :deep(.hljs-literal) { color: #865900; }
.code-block :deep(.hljs-title), .code-block :deep(.hljs-function) { color: #215ac4; }
.code-block :deep(.hljs-attr), .code-block :deep(.hljs-property) { color: #a03d20; }
@media (prefers-color-scheme: dark) {
  .code-block :deep(.hljs-keyword), .code-block :deep(.hljs-selector-tag) { color: #ff7b72; }
  .code-block :deep(.hljs-string), .code-block :deep(.hljs-regexp) { color: #a5d6ff; }
  .code-block :deep(.hljs-number), .code-block :deep(.hljs-literal) { color: #79c0ff; }
  .code-block :deep(.hljs-title), .code-block :deep(.hljs-function) { color: #d2a8ff; }
  .code-block :deep(.hljs-attr), .code-block :deep(.hljs-property) { color: #ffa657; }
}
</style>
