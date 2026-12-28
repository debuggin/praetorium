import { svelte } from '@sveltejs/vite-plugin-svelte'
import { defineConfig } from 'vite'

export default defineConfig({
  plugins: [svelte()],
  build: { target: 'es2023', assetsInlineLimit: 0 },
  worker: { format: 'es' },
  // `npm run dev` shows the pages of the program that runs, which has to be told apart from other sites.
  server: { proxy: { '/api': { target: 'http://127.0.0.1:8790', headers: { origin: 'http://127.0.0.1:8790', 'sec-fetch-site': 'same-origin' } } } },
})
