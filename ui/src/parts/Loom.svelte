<script lang="ts">
  // The last hours of calls: a line for each tool, a knot for each call, which cools towards the past. It stands above every view.
  import { untrack } from 'svelte'
  import { data } from '../lib/data.svelte.ts'
  import { route, to } from '../lib/route.svelte.ts'
  import { many, timeOf } from '../lib/words.ts'
  import Fade from './Fade.svelte'

  const HOURS = 12
  const tools = ['pensum', 'tabula', 'forma']
  let { marks = data.marks }: { marks?: typeof data.marks } = $props()
  const id = $props.id()
  let width = $state(0)
  let now = $state(Date.now())
  $effect(() => {
    const timer = setInterval(() => (now = Date.now()), 15_000)
    return () => clearInterval(timer)
  })
  $effect(() => {
    void marks
    now = Date.now()
  })
  const L = 50
  const since = $derived(now - HOURS * 3_600_000)
  const recent = $derived(marks.filter(([at]) => at >= since))
  const x = (at: number) => L + ((at - since) / (now - since)) * (width - L - 6)
  const path = (tool: string, dull: boolean) => recent.filter(([, own, state]) => own === tool && state !== 2 && state > 2 === dull).map(([at]) => `M${x(at).toFixed(1)} 0h.01`).join('')

  // A call that has just come in runs along its line once, all the way, whatever comes in behind it. Of those that are told
  // in the same moment one is drawn on each line, since they would lie on each other.
  let runs = $state.raw<{ key: number; lane: number; far: number }[]>([])
  const still = matchMedia('(prefers-reduced-motion: reduce)')
  let count = 0
  let newest = 0
  $effect(() => {
    const last = marks.at(-1)
    if (!last) return
    if (newest && !still.matches && !document.hidden) {
      const lanes = new Set(marks.filter(([at]) => at > newest).map(([, tool]) => tools.indexOf(tool)))
      const far = untrack(() => width) - L - 6
      if (lanes.size) runs = [...untrack(() => runs), ...[...lanes].map((lane) => ({ key: count++, lane, far }))]
    }
    newest = last[0]
  })

  function open(event: MouseEvent) {
    // The keyboard points at no moment.
    if (!event.detail) return route.go(to('history', { since: String(Math.round(since)) }))
    const area = (event.currentTarget as HTMLElement).getBoundingClientRect()
    const at = since + ((event.clientX - area.left - L) / (width - L)) * (now - since)
    const half = 15 * 60_000
    route.go(to('history', { since: String(Math.round(at - half)), until: String(Math.round(at + half)) }))
  }
</script>

<button class="loom" bind:clientWidth={width} onclick={open} data-tip="Tool calls since {timeOf(since)}" aria-label="{many(recent.length, 'call')} in the last {HOURS} hours, open the history">
  <svg {width} height="42" aria-hidden="true">
    <defs>
      <Fade id="{id}-heat" from={L} to={width - 6} />
    </defs>
    {#each tools as tool, lane (tool)}
      <g transform="translate(0 {7 + lane * 14})">
        <text x="0" y="4">{tool}</text>
        <path d="M{L} 0H{width - 6}" stroke="var(--line-strong)" />
        <path d={path(tool, false)} stroke="url(#{id}-heat)" stroke-width="5" stroke-linecap="round" />
        <path class="dull" d={path(tool, true)} stroke="var(--dull)" stroke-width="5" stroke-linecap="round" />
        <!-- A call that failed is a cross, not only red. -->
        {#each recent.filter(([, own, state]) => own === tool && state === 2) as [at], n (n)}<path d="M{x(at) - 3} -3l6 6m0-6l-6 6" stroke="var(--red)" stroke-width="1.500" />{/each}
      </g>
    {/each}
  </svg>
  <!-- Beside the picture and not in it, so that the browser moves the point alone and draws nothing anew. -->
  {#each runs as { key, lane, far } (key)}<i style:left="{L - 3}px" style:top="{4 + lane * 14}px" style:--far={far} onanimationend={() => (runs = runs.filter((one) => one.key !== key))}></i>{/each}
</button>

<style>
  .loom {
    position: relative;
    flex: 1 1 300px;
    min-width: 160px;
    height: 42px;
  }
  text {
    font-size: 11px;
  }
  i {
    position: absolute;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--ember);
    pointer-events: none;
    animation: run calc(var(--far) / var(--strand) * 1s) linear forwards;
  }
  @keyframes run {
    to {
      transform: translateX(calc(var(--far) * 1px));
    }
  }
</style>
