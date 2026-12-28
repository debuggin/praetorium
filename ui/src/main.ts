import '@fontsource-variable/hanken-grotesk/wght.css'
import '@fontsource/commit-mono/latin-400.css'
import './look.css'
import { mount } from 'svelte'
import App from './App.svelte'

mount(App, { target: document.getElementById('app')! })
