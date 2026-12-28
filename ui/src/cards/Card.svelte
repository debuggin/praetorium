<script lang="ts">
  // What every card is: a name, at most one large number, and its content. A card is given what it shows and takes the
  // rest itself, so it can stand on any page; it looks at the room it has and not at the window.
  import type { Snippet } from 'svelte'
  import { data } from '../lib/data.svelte.ts'
  import { keep } from '../lib/route.svelte.ts'
  import Fresh from '../parts/Fresh.svelte'
  import Copy from '../parts/Copy.svelte'
  import Nothing from '../parts/Nothing.svelte'
  import Num from '../parts/Num.svelte'
  let { title, number, about, all, n = 0, says, link, needs, list, children }: {
    title: string
    number?: number
    about?: Snippet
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

<section class="card stand" data-move="card {title}">
  <header>
    <h2 class="cut">{title}</h2>
    {#if all}<Copy {all} {n} {says} />{/if}
    {#if link}<a class="pill tight push" href={link.href}>{link.name}</a>{/if}
  </header>
  {#if away}
    <Nothing kind={data.tasksAway ? 'failed' : 'loading'} says={data.tasksAway ?? 'Loading tasks'} />
  {:else}
    <div class="body">
      {#if number !== undefined}<p class="big"><span class="number"><Num of={number} /></span><span class="quiet">{@render about?.()}</span></p>{/if}
      <div class="content scroll" {@attach keep(`card ${title}`)} {@attach list?.hold}>{#if list}<Fresh n={list.fresh} take={list.take} />{/if}{@render children()}</div>
    </div>
  {/if}
</section>

<style>
  .stand {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    padding: 16px 20px;
    container: card / size;
  }
  .body {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
  }
  .big {
    display: flex;
    flex: none;
    align-items: center;
    gap: 16px;
    margin-bottom: 12px;
  }
  .content {
    flex: 1;
    margin: 0 -12px;
    padding: 0 12px;
    container: list / inline-size;
  }
  /* A number has room for one digit more, so that nothing beside it moves when it grows. */
  .big .number {
    min-width: 1.35em;
  }
  .content > :global(.hold) {
    margin-inline: -12px;
  }
  /* A wide card has its number beside what stands in it, so that more of that is seen. */
  @container card (min-width: 860px) {
    .body {
      flex-direction: row;
      gap: 24px;
    }
    .big {
      flex-direction: column;
      align-items: flex-start;
      gap: 4px;
      width: 132px;
    }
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
      font-size: 32px;
    }
    header :global(.pill) {
      display: none;
    }
  }
</style>
