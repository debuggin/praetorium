<script lang="ts">
  // The glyph that copies a reference: the same on every row, card, node and panel. Nothing opens by it.
  import { copy, together } from '../lib/picks.svelte.ts'
  import Pin from './Pin.svelte'
  import Icon from './Icon.svelte'
  let { line, all, n = 0, says, pin, chosen = false }: {
    chosen?: boolean
    pin?: string
    /** One thing. */
    line?: () => string
    /** Or a group, how many it has and what it is, as in "items waiting for p-5tb8e". */
    all?: () => string[] | Promise<string[]>
    n?: number
    says?: string
  } = $props()
  let done = $state(false)
  let timer = 0
  async function click(event: MouseEvent) {
    event.stopPropagation()
    event.preventDefault()
    done = await copy(line ? line() : Promise.resolve(all!()).then((lines) => together(lines, says)))
    clearTimeout(timer)
    timer = window.setTimeout(() => (done = false), 1400)
  }
  const title = $derived(line ? 'Copy a reference to paste to an agent' : `Copy references to all ${n}, to paste to an agent`)
</script>

{#if line || n}
  <button class={['copy', { done }]} onclick={click} data-tip={title} data-shortcut={line || chosen ? 'C' : undefined} aria-label={title}><Icon name={done ? 'done' : 'copy'} size={16} />{#if !line}<span>{n}</span>{/if}</button>
{/if}
{#if pin}<Pin source={pin} />{/if}
