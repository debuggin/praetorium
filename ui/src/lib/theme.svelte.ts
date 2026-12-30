// Whether the pages are drawn light or dark now. lib/light.svelte.ts decides it and says it at the root; whoever takes a colour
// from there, as a canvas does, has to hear of it after that and not before.
const root = document.documentElement
const read = () => ({
  now: root.dataset.theme === 'light' ? 'light' : 'dark',
  ink: root.style.getPropertyValue('--ink'),
} as const)
export const theme = $state(read())
new MutationObserver(() => Object.assign(theme, read())).observe(root, { attributeFilter: ['data-theme', 'style'] })
