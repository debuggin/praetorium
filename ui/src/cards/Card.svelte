<script lang="ts">
  // What every card is: a name, at most one large number, and its content. A card is given what it shows and takes the
  // rest itself, so it can stand on any page; it looks at the room it has and not at the window.
  import type { Snippet } from 'svelte'
  import { data } from '../lib/data.svelte.ts'
  import { keep } from '../lib/route.svelte.ts'
  import Fresh from '../parts/Fresh.svelte'
  import Copy from '../parts/Copy.svelte'
  import Nothing from '../parts/Nothing.svelte'
  import Pin from '../parts/Pin.svelte'
  import Num from '../parts/Num.svelte'
  let { title, pin, number, about, numbers, whole = false, all, n = 0, says, link, needs, list, children }: {
    title: string
    pin?: string
    number?: number
    about?: Snippet
    /** Several numbers, in the place of the one. */
    numbers?: Snippet
    /** It is as high as what stands in it, and does not scroll. */
    whole?: boolean
    /** What the copy glyph gives: a line for each thing, how many, and what they are. */
    all?: () => string[] | Promise<string[]>
    n?: number
    says?: string
    link?: { name: string; href: string }
    /** Without this there is nothing to show but why. */
    needs?: 'tasks'
    /** What stands in it, when it is a list that keeps still under the hand. */
    list?: { fresh: number; take: () => void; hold: (element: HTMLElement) => () => void }
    children: Snippet
  } = $props()
  const away = $derived(needs === 'tasks' && (data.tasksAway || !data.has.tasks))
</script>

<section class={["card stand", { whole }]} data-move="card {title}">
  <header>
    <h2 class="cut">{title}</h2>
    {#if all}<Copy {all} {n} {says} />{/if}
    {#if pin}<Pin source={pin} />{/if}
    {#if link}<a class="pill tight push" href={link.href}>{link.name}</a>{/if}
  </header>
  {#if away}
    <Nothing kind={data.tasksAway ? 'failed' : 'loading'} says={data.tasksAway ?? 'Asking pensum'} />
  {:else}
    {#if number !== undefined}<p class="big"><span class="number"><Num of={number} /></span><span class="quiet">{@render about?.()}</span></p>
    {:else if numbers}<div class="big">{@render numbers()}</div>{/if}
    <div class={["content", { scroll: !whole }]} {@attach keep(`card ${title}`)} {@attach list?.hold}>{#if list}<Fresh n={list.fresh} take={list.take} />{/if}{@render children()}</div>
  {/if}
</section>

<style>
  .stand {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    padding: 14px 18px;
    container: card / size;
  }
  .whole {
    container-type: inline-size;
  }
  .big {
    display: flex;
    align-items: center;
    gap: 14px;
    margin-bottom: 10px;
  }
  .content {
    flex: 1;
    margin: 0 -10px;
    padding: 0 10px;
    container: list / inline-size;
  }
  /* A number has room for one digit more, so that nothing beside it moves when it grows. */
  .big .number {
    min-width: 1.35em;
  }
  .content > :global(.hold) {
    margin-inline: -10px;
  }
  /* A low card gives its room to the content, a narrow one its numbers less. */
  @container card (max-height: 250px) {
    .big .number {
      font-size: 32px;
    }
    .big {
      margin-bottom: 4px;
    }
  }
  @container card (max-width: 300px) {
    .big .number {
      font-size: 38px;
    }
    header :global(.pill) {
      display: none;
    }
  }
</style>
