import { svelte } from '@sveltejs/vite-plugin-svelte'
import { defineConfig, type Plugin } from 'vite'

/** Nothing is drawn before the page knows whether it is light or dark (lib/light), which only the browser remembers. Vite
    writes the tag itself, and keeps nothing of what ours says. */
const first: Plugin = {
  name: 'nothing-before-the-theme',
  transformIndexHtml: { order: 'post', handler: (html) => html.replace('<script type="module"', '$& blocking="render"') },
}

export default defineConfig({
  plugins: [svelte(), first],
  build: { target: 'es2023', assetsInlineLimit: 0 },
  worker: { format: 'es' },
  // `npm run dev` shows the pages of the program that runs, which has to be told apart from other sites.
  server: { proxy: { '/api': { target: 'http://127.0.0.1:8790', headers: { origin: 'http://127.0.0.1:8790', 'sec-fetch-site': 'same-origin' } }, '/plugins': { target: 'http://127.0.0.1:8790', headers: { origin: 'http://127.0.0.1:8790' } } } },
})
