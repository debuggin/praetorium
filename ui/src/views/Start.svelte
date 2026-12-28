<script lang="ts">
  // The page that answers without a question: who works at what and how long in silence, whether today is fast or slow,
  // what comes next and what it waits for, and which claimed work nobody has touched.
  import { keep } from '../lib/route.svelte.ts'
  import Asked from '../cards/Asked.svelte'
  import AtWork from '../cards/AtWork.svelte'
  import Claimed from '../cards/Claimed.svelte'
  import Finished from '../cards/Finished.svelte'
  import Left from '../cards/Left.svelte'
  import Next from '../cards/Next.svelte'
  import Speed from '../cards/Speed.svelte'
  let least = $state(0)
</script>

<div class="room">
  <div class="start scroll" style:--least="{Math.max(260, least)}px" {@attach keep('start')}>
    <div class="wide"><AtWork /></div>
    <Speed />
    <Next />
    <Claimed />
    <Finished />
    <div class="wide asked"><Asked bind:least /></div>
    <Left />
  </div>
</div>

<style>
  .room {
    height: 100%;
    container: room / size;
  }
  .start {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    /* On a large page 1.5 to 0.9 to 1. The last row is never lower than what its picture needs; the first gives way for it
       down to 230, then the second down to 210, and then the page scrolls. */
    --all: calc(100cqh - 24px);
    --last: max(var(--least), var(--all) / 3.4);
    --rest: calc(var(--all) - var(--last));
    --second: clamp(210px, var(--rest) - 230px, max(240px, var(--rest) * 0.375));
    grid-template-rows: max(230px, var(--rest) - var(--second)) var(--second) var(--last);
    gap: 12px;
    height: 100%;
    /* Cards that travel come from outside now and then. */
    overflow-x: hidden;
  }
  .wide {
    display: grid;
    grid-column: span 2;
    min-width: 0;
    min-height: 0;
  }
  /* Each entry keeps to one line, so that many are seen; the tooltip has the whole. Only the title of an item
     in a narrow card takes two. */
  .start :global(.row .lines) {
    display: block;
    line-height: inherit;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .start :global(.task > :is(i, svg)) {
    align-self: center;
    margin-top: 0;
  }
  @container list (max-width: 300px) {
    .start :global(.task .title) {
      --n: 2;
      display: -webkit-box;
      line-height: 1.35;
      white-space: normal;
    }
  }
  @container room (max-width: 1080px) {
    .start {
      grid-template-columns: repeat(2, minmax(0, 1fr));
      grid-template-rows: none;
      grid-auto-rows: auto;
    }
    .start > :global(*) {
      min-height: 350px;
    }
    .start > .asked {
      min-height: max(350px, var(--least));
    }
    .wide {
      grid-column: 1 / -1;
    }
  }
  @container room (max-width: 640px) {
    .start {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
