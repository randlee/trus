import { defineConfig, mergeConfig } from 'vitest/config';
import viteConfig from './vite.config';

export default mergeConfig(viteConfig, defineConfig({
  test: { environment: 'jsdom', include: ['test/contracts.spec.ts', 'src/contracts/**/*.test.ts'] },
}));
