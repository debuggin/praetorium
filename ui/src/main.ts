import '@fontsource-variable/hanken-grotesk/wght.css'
import '@fontsource/commit-mono/latin-400.css'
import './look.css'
import './touch.css'
import './lib/choice-line.ts'
import { mount } from 'svelte'
import App from './App.svelte'

// The fonts lie beside the pages. With them there from the first drawing no line breaks anew when they come.
await Promise.allSettled(['400 14px "Hanken Grotesk Variable"', '400 14px "Commit Mono"'].map((font) => document.fonts.load(font)))
mount(App, { target: document.getElementById('app')! })
