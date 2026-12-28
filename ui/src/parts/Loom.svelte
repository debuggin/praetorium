<script lang="ts">
  // The last hours of calls: a line for each tool, a knot for each call, which cools towards the past. It stands above every view.
  import { data } from '../lib/data.svelte.ts'
  import { route, to } from '../lib/route.svelte.ts'
  import { many, timeOf } from '../lib/words.ts'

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
  const path = (tool: string) => recent.filter(([, own, state]) => own === tool && state !== 2).map(([at]) => `M${x(at).toFixed(1)} 0h.01`).join('')

  // A call that has just come in runs along its line once.
  let run = $state<{ key: number; lane: number } | null>(null)
  let newest = 0
  $effect(() => {
    const last = marks.at(-1)
    if (!last) return
    if (newest && last[0] > newest) run = { key: last[0], lane: tools.indexOf(last[1]) }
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

<button class="loom" bind:clientWidth={width} onclick={open} data-tip="Calls to the three tools since {timeOf(since)}. A click opens that half hour in the history." aria-label="{many(recent.length, 'call')} in the last {HOURS} hours, open the history">
  <svg {width} height="42" aria-hidden="true">
    <defs>
      <linearGradient id="{id}-heat" gradientUnits="userSpaceOnUse" x1={L} x2={width - 6} y1="0" y2="0">
        <stop offset="0" stop-color="var(--ash)" /><stop offset=".7" stop-color="var(--warm)" /><stop offset="1" stop-color="var(--ember)" />
      </linearGradient>
    </defs>
    {#each tools as tool, lane (tool)}
      <g transform="translate(0 {7 + lane * 14})">
        <text x="0" y="4">{tool}</text>
        <path d="M{L} 0H{width - 6}" stroke="var(--line-strong)" />
        <path d={path(tool)} stroke="url(#{id}-heat)" stroke-width="5" stroke-linecap="round" />
        <!-- A call that failed is a cross, not only red. -->
        {#each recent.filter(([, own, state]) => own === tool && state === 2) as [at], n (n)}<path d="M{x(at) - 3} -3l6 6m0-6l-6 6" stroke="var(--red)" stroke-width="1.500" />{/each}
        {#if run?.lane === lane}{#key run.key}<circle class="run" cx={L} r="3" fill="var(--ember)" style:--to="{width - L - 6}px" />{/key}{/if}
      </g>
    {/each}
  </svg>
</button>

<style>
  .loom {
    flex: 1 1 300px;
    min-width: 160px;
    height: 42px;
  }
  text {
    font-size: 11px;
  }
  .run {
    animation: run calc(var(--travel) * 3) var(--ease) forwards;
  }
  @keyframes run {
    85% {
      opacity: 1;
    }
    to {
      transform: translateX(var(--to));
      opacity: 0;
    }
  }
</style>
