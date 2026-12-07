import { fileURLToPath } from 'node:url';
import typegpu from 'unplugin-typegpu/vite';
import wasm from 'vite-plugin-wasm';
import { defineConfig } from 'vitest/config';

// The engine's dev pages (dev/) and its tests. The engine compiles its "use gpu" functions to WGSL; the
// Rust core (src/core/wasm, from npm run wasm) is imported as an ES module.
export default defineConfig({
  plugins: [typegpu(), wasm()],
  resolve: {
    // The dev pages reach the engine through one entry, as an app does; TypeScript sees src/animation-api.d.ts there.
    alias: { '@animation': fileURLToPath(new URL('./src/animation/player.ts', import.meta.url)) },
  },
  server: { fs: { allow: ['..'] } },
  test: { environment: 'jsdom' },
});
