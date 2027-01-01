import { existsSync, readFileSync } from 'node:fs';
import { defineConfig } from 'vite';
import vue from '@vitejs/plugin-vue';
const { info: { version } } = JSON.parse(readFileSync(new URL('../api/openapi.json', import.meta.url), 'utf8')) as { info: { version: string } };
const input: Record<string, string> = { index: 'index.html' };
if (existsSync('desktop.html')) input.desktop = 'desktop.html';
export default defineConfig({ define: { __TRUS_VERSION__: JSON.stringify(version) }, plugins: [vue()], build: { modulePreload: { polyfill: false }, rollupOptions: { input }, emptyOutDir: true } });
