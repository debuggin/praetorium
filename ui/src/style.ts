// The parts of the look on one page, to be seen with `npm run dev` at /style.html?light. It is not in the program.
import '@fontsource-variable/hanken-grotesk/wght.css'
import '@fontsource/commit-mono/latin-400.css'
import './look.css'
import { mount } from 'svelte'
import Style from './Style.svelte'

document.documentElement.dataset.theme = location.search === '?light' ? 'light' : 'dark'
mount(Style, { target: document.getElementById('app')! })
