// The viewer bundle (src/viewer.ts): the resort viewer with the engine as one module, the core's
// WebAssembly beside it, for liftradar.eu (npm run viewer, tools/viewer.mjs). Not a library build:
// that would inline the WebAssembly into the script.
import typegpu from 'unplugin-typegpu/vite';
import { defineConfig } from 'vite';
import wasm from 'vite-plugin-wasm';

export default defineConfig({
  plugins: [typegpu(), wasm()],
  base: './',
  build: {
    outDir: 'dist-viewer',
    emptyOutDir: true,
    target: 'es2022',
    copyPublicDir: false,
    assetsInlineLimit: 0,
    rollupOptions: {
      input: 'src/viewer.ts',
      preserveEntrySignatures: 'exports-only',
      output: { entryFileNames: 'viewer.js', chunkFileNames: '[name]-[hash].js', assetFileNames: '[name]-[hash][extname]' },
    },
  },
});
