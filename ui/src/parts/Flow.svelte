<script lang="ts">
  // Bands between columns: which app and account asked, with which model, which tool. What was asked within the last
  // hour is warm.
  import { to } from '../lib/route.svelte.ts'
  import Account from './Account.svelte'
  import { data } from '../lib/data.svelte.ts'
  import { app, count } from '../lib/words.ts'
  type Way = { app: string; account: string | null; model: string | null; tool: string; count: number; fresh: number }
  let { ways, since, height = 236, least = $bindable(0) }: { ways: Way[]; since: number; height?: number; /** The height below which its words would not fit. */ least?: number } = $props()

  let width = $state(600)
  const keys: ((way: Way) => string)[] = [(way) => `${way.app}|${data.ownerOf(way.app, way.account) ?? ''}`, (way) => way.model ?? '?', (way) => way.tool]
  // Each box is high enough for its words, however little it stands for. Many of them stand closer, so that the picture does
  // not grow with each: fifteen take no more room than ten do otherwise.
  const most = $derived(Math.max(0, ...keys.map((key) => new Set(ways.map(key)).size)))
  const [LEAST, GAP] = $derived(most > 9 ? [20, 3] : [26, 8])
  const H = $derived(Math.max(height, most * (LEAST + GAP)))
  $effect(() => {
    least = most * (LEAST + GAP)
  })
  const columns = $derived.by(() => {
    return keys.map((key) => {
      const sums = new Map<string, number>()
      for (const way of ways) sums.set(key(way), (sums.get(key(way)) ?? 0) + way.count)
      const sorted = [...sums].sort((a, b) => b[1] - a[1])
      const free = H - GAP * (sorted.length - 1)
      // What would be too low gets the least height; the rest share what is left. Taking from them can make another too low.
      const low = new Set<string>()
      let share = 0
      for (let before = -1; before !== low.size; ) {
        before = low.size
        const rest = sorted.filter(([name]) => !low.has(name)).reduce((sum, [, n]) => sum + n, 0) || 1
        share = (free - low.size * LEAST) / rest
        for (const [name, n] of sorted) if (n * share < LEAST) low.add(name)
      }
      let y = 0
      const spots = new Map(
        sorted.map(([name, n]) => {
          const h = low.has(name) ? LEAST : n * share
          const spot = { name, n, y, h, left: y, right: y }
          y += h + GAP
          return [name, spot] as const
        }),
      )
      return { key, spots }
    })
  })
  const W = 158
  const x = (column: number) => (column * (width - W)) / 2
  const bands = $derived.by(() => {
    const ends = columns.map(({ spots }) => new Map([...spots].map(([name, spot]) => [name, { left: spot.y, right: spot.y }])))
    return [0, 1].flatMap((c) => {
      const sums = new Map<string, { a: string; b: string; tool: string; n: number; fresh: number }>()
      for (const way of ways) {
        const [a, b] = [columns[c].key(way), columns[c + 1].key(way)]
        const id = `${a}>${b}>${way.tool}`
        if (!sums.has(id)) sums.set(id, { a, b, tool: way.tool, n: 0, fresh: 0 })
        sums.get(id)!.n += way.count
        sums.get(id)!.fresh += way.fresh
      }
      const order = (name: string, column: number) => columns[column].spots.get(name)!.y
      return [...sums.values()]
        .sort((p, q) => order(p.a, c) - order(q.a, c) || order(p.b, c + 1) - order(q.b, c + 1))
        .map(({ a, b, tool, n, fresh }) => {
          const [from, into] = [columns[c].spots.get(a)!, columns[c + 1].spots.get(b)!]
          const [ha, hb] = [(n / from.n) * from.h, (n / into.n) * into.h]
          const [ya, yb] = [ends[c].get(a)!, ends[c + 1].get(b)!]
          const [ax, bx, mid] = [x(c) + W, x(c + 1), (x(c) + W + x(c + 1)) / 2]
          // The share that is fresh lies on top.
          const part = (fa: number, fb: number) => {
            const path = `M${ax} ${ya.right}C${mid} ${ya.right} ${mid} ${yb.left} ${bx} ${yb.left}V${yb.left + fb}C${mid} ${yb.left + fb} ${mid} ${ya.right + fa} ${ax} ${ya.right + fa}Z`
            ya.right += fa
            yb.left += fb
            return path
          }
          const hot = fresh ? Math.max(fresh / n, Math.min(1, 2 / Math.max(ha, hb))) : 0
          return { id: `${c}${a}${b}${tool}`, fire: part(ha * hot, hb * hot), path: part(ha * (1 - hot), hb * (1 - hot)), tool, n, fresh }
        })
    })
  })
  const label = (column: number, name: string) => {
    if (column) return name === '?' ? 'model unknown' : name
    const [key, own] = name.split('|')
    return data.nameOf(key, own)
  }
  const link = (column: number, name: string) => {
    const [key, own] = name.split('|')
    const filter: Record<string, string>[] = [{ app: key, account: data.foldersOf(key, own || null) }, { model: name }, { tool: name }]
    return to('history', { ...filter[column], since: String(since) })
  }
</script>

<div bind:clientWidth={width}>
  <svg {width} height={H} role="img" aria-label="Calls by account, model and tool">
    {#each bands as band (band.id)}
      <g data-tip="{count(band.n)} calls to {band.tool}{band.fresh ? `, ${count(band.fresh)} of them within the last hour` : ''}">
        <path d={band.path} />{#if band.fresh}<path d={band.fire} class="fresh" />{/if}
      </g>
    {/each}
    {#each columns as { spots }, column (column)}
      {#each spots.values() as spot (spot.name)}
        <a href={link(column, spot.name)} data-tip="{column ? label(column, spot.name) : data.accountOf(spot.name.split('|')[0], spot.name.split('|')[1])}: {count(spot.n)} calls">
          <rect x={x(column) + 0.5} y={spot.y + 0.5} width={W - 1} height={spot.h - 1} rx={Math.min(9, spot.h / 2)} />
          <foreignObject x={x(column)} y={spot.y} width={W} height={spot.h}><div class="label">{#if column}<span class="cut">{label(column, spot.name)}</span>{:else}<Account of={spot.name.split('|')[0]} account={spot.name.split('|')[1]} under={spot.h >= 38} />{/if}<b>{count(spot.n)}</b></div></foreignObject>
        </a>
      {/each}
    {/each}
  </svg>
</div>

<style>
  path {
    fill: var(--ash);
    opacity: 0.3;
  }
  .fresh {
    fill: var(--ember);
    opacity: 0.85;
  }
  g:hover path {
    opacity: 0.7;
  }
  rect {
    fill: var(--raised);
    stroke: var(--line);
  }
  .label {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    height: 100%;
    padding: 0 10px;
    font-size: 12.5px;
  }
  .label b {
    font-weight: 500;
    font-variant-numeric: tabular-nums;
  }
  a:hover rect {
    stroke: var(--ink-3);
  }
</style>
