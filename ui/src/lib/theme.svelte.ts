// Whether the pages are drawn light or dark now. lib/light.svelte.ts decides it and says it at the root; whoever takes a colour
// from there, as a canvas does, has to hear of it after that and not before.
const read = () => (document.documentElement.dataset.theme === 'light' ? 'light' : 'dark')
export const theme = $state<{ now: 'light' | 'dark' }>({ now: read() })
new MutationObserver(() => (theme.now = read())).observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] })
