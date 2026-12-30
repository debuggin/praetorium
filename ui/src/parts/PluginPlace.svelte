<script lang="ts">
  // The place of one part of a plugin: a page, a card or a detail. The plugin draws into it, and what is wrong with the plugin
  // is said here and nowhere else.
  import { untrack } from 'svelte'
  import { boards } from '../lib/boards.svelte.ts'
  import { phone } from '../lib/phone.ts'
  import { begin, plugins, type Kind } from '../lib/plugins.svelte.ts'
  import { route } from '../lib/route.svelte.ts'
  import { theme } from '../lib/theme.svelte.ts'
  let { plugin, kind, name, words = {}, id = '', title = () => {}, page }: {
    plugin: string; kind: Kind; name: string; words?: Record<string, string>; id?: string; title?: (text: string) => void
    /** Which of the pages of a board it is, and how its words are chosen there. */
    page?: { n: number; say: (words: Record<string, string>, step: boolean) => void }
  } = $props()
  let element = $state<HTMLElement>()
  let wrongs = $state.raw(new Map<string, string>())
  const lacks = $derived(plugins.lacks(plugin, kind, name))
  /** Each is said once, however many queries it stops. */
  const says = $derived(lacks ? [lacks] : [...new Set(wrongs.values())])
  // Visibility also has to be followed when the list of plugins arrives after the board.
  let place = $state.raw<ReturnType<typeof begin>>()
  const seen = $derived(page ? boards.sees(page.n) : kind !== 'widgets' || boards.sees(0))

  $effect(() => {
    if (!element || !plugins.ready || lacks) return
    const own = { plugin, kind, name, element, id }
    return untrack(() => {
      wrongs = new Map()
      const now = begin({
        ...own,
        words: () => words,
        say: page && ((words, step) => page.say(words, step)),
        title: (text) => title(text),
        says(what, wrong) {
          if ((wrongs.get(what) ?? '') === wrong) return
          const all = new Map(wrongs)
          if (wrong) all.set(what, wrong)
          else all.delete(what)
          wrongs = all
        },
      }, seen)
      place = now
      return () => {
        place = undefined
        now.end()
      }
    })
  })
  $effect(() => place?.sees(seen))
  const around = $derived(JSON.stringify([words, theme.now, theme.ink, phone.current]))
  let was = ''
  $effect(() => {
    const now = around
    if (was && was !== now) untrack(() => place?.change())
    was = now
  })
  // What a row of the plugin opens is marked there, as in all lists.
  $effect(() => {
    const { last } = route
    for (const link of element?.querySelectorAll<HTMLElement>('[data-in]') ?? []) {
      if (link.dataset.in === last) link.setAttribute('aria-current', 'true')
      else link.removeAttribute('aria-current')
    }
  })
</script>

<div class="plugin" data-plugin={plugin}>
  {#each says as text (text)}
    {const [first, ...more] = $derived(text.split('\n'))}
    <div class="wrong" role="alert"><p>{first}</p>{#if more.length}<pre class="code">{more.join('\n')}</pre>{/if}</div>
  {/each}
  {#if !lacks}<div class="drawn" bind:this={element}></div>{/if}
</div>

<style>
  .plugin {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
    height: 100%;
  }
  .drawn {
    flex: 1;
    min-width: 0;
    min-height: 0;
  }
  .wrong {
    flex: none;
    margin-bottom: 10px;
    padding: 10px 14px;
    border-left: 2px solid var(--red);
    color: var(--ink-2);
    overflow-wrap: anywhere;
  }
  pre {
    margin: 8px 0 0;
    white-space: pre-wrap;
  }
</style>
