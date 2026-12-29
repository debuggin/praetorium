<script lang="ts">
  import { above, asThing, counted, isCut, plain, type Found } from '../lib/code.ts'
  import { untrack } from 'svelte'
  import { data, get } from '../lib/data.svelte.ts'
  import { write } from '../lib/reference.ts'
  import { into, keep, keeps, route } from '../lib/route.svelte.ts'
  import { capital } from '../lib/words.ts'
  import Again from '../parts/Again.svelte'
  import Copy from '../parts/Copy.svelte'
  import Hold from '../parts/Hold.svelte'
  import Lines from '../parts/Lines.svelte'
  import Nothing from '../parts/Nothing.svelte'
  import Side, { type Group } from '../parts/Side.svelte'

  import { filtered } from '../lib/boards.svelte.ts'
  let { pinned }: { pinned?: URLSearchParams } = $props()
  const ask = (key: string) => pinned ? pinned.get(key) ?? '' : route.ask(key)
  const asked = $derived({ pattern: ask('pattern'), path: ask('path') || data.roots[0] || '', glob: ask('glob'), lang: ask('lang'), ignore_case: ask('case') === 'any' })
  const key = $derived(JSON.stringify(asked))
  let form = $state({ pattern: '', path: '', glob: '' })
  // What one types stays in the fields until one searches, whatever one picks or wherever one goes meanwhile.
  const told = () => ({ pattern: asked.pattern, path: asked.path, glob: asked.glob })
  $effect(() => pinned ? undefined : untrack(() => keeps('form', { save: () => ({ ...form }), load: (value) => (form = (value as typeof form | undefined) ?? told()) })))
  // The folder that nobody has chosen is only known once the folders are.
  $effect(() => {
    const { path } = asked
    untrack(() => (form.path ||= path))
  })
  let found = $state.raw<Found | null>(null)
  let wrong = $state('')
  let busy = $state(false)
  $effect(() => {
    void data.code
    const words = JSON.parse(key)
    if (!words.pattern || !words.path) return void ((found = null), (wrong = ''))
    const stop = new AbortController()
    busy = true
    get<Found>('code', words, stop.signal).then(
      (all) => ((found = all), (wrong = ''), (busy = false)),
      (e) => stop.signal.aborted || ((found = null), (wrong = e.message), (busy = false)),
    )
    return () => stop.abort()
  })
  const search = (event: SubmitEvent) => (event.preventDefault(), route.set(form))
  /** What is picked beside the fields counts together with what stands in them. */
  function pick(words: { path?: string; lang?: string; case?: string }) {
    if (words.path) form.path = words.path
    route.set({ ...form, ...words })
  }
  /** When one file alone was searched, what is told as the folder is the file itself. */
  const file = (path: string) => (plain(found!.base).endsWith(`/${path}`) ? plain(found!.base) : `${plain(found!.base)}/${path}`)

  const root = $derived(found ? above(found.base, data.roots) : '')
  const named = (path: string, line: number, name: string | null) => write.code(root.split('/').at(-1)!, file(path).slice(root.length + 1), line, name ?? path.split('/').at(-1)!)
  const every = $derived((found?.files ?? []).flatMap(({ path, parts }) => parts.map((part) => [path, part.lines.find((line) => line.hit)?.number ?? part.from, part.name] as const)))

  const ghost = $derived(asked.lang ? 'Search code by pattern, as in price($A)' : 'Search code by regular expression')
  const groups = $derived.by((): Group[] => {
    const folders = data.roots.map((path) => ({ key: path, name: plain(path).split('/').at(-1)!, title: path, on: plain(asked.path) === plain(path), pick: () => pick({ path }) }))
    const ways = ['', 'bash', 'c', 'cpp', 'cs', 'go', 'java', 'js', 'lua', 'py', 'rust', 'ts'].map((lang) => ({ key: lang, name: lang ? `Syntax of ${lang}` : 'Text', on: asked.lang === lang, pick: () => pick({ lang }) }))
    return [{ name: 'Where agents worked', parts: folders }, { name: 'Search by', parts: ways }]
  })
</script>

<div class="view">
  {#if !pinned}<Side name="Code" {groups} />{/if}
  <section class="card bench">
    {#if !pinned}<form class="bar" onsubmit={search}>
      <input class="field code" placeholder={ghost} aria-label={ghost} bind:value={form.pattern} />
      <input class="field code" placeholder="Folder or file" aria-label="Folder or file" bind:value={form.path} />
      <input class="field code glob" placeholder="Only files like *.rs !tests" aria-label="Only files like *.rs !tests" bind:value={form.glob} />
      {#if !asked.lang}<button type="button" class="pill" aria-pressed={asked.ignore_case} onclick={() => pick({ case: asked.ignore_case ? '' : 'any' })}>Any case</button>{/if}
      <button class="pill on">Search</button>
      <Again />
    </form>{/if}
    <div class={['scroll rows', { busy }]} {@attach keep('list')}>
      {#if wrong}<Nothing kind="failed" says={wrong} />
      {:else if found}
        <p class="quiet small lead">{found.notes.join('. ')}{found.files.length ? `, below ${root}` : ''}<Copy pin={filtered('code', { path: asked.path })} all={() => every.map((one) => named(...one))} n={every.length} says="places in code for {asked.pattern}" /></p>
        {#each found.files as { path, parts }, f (f)}
          <h2 class="code">{path}</h2>
          {#each parts as part, n (n)}
            <div class="part">
              {#if part.name}
                <Hold thing={asThing(file(path), part.name, part.from)} line={() => named(path, part.from, part.name)}><a class="row name" {...into(asThing(file(path), part.name, part.from))}><b>{part.name}</b><span class="quiet small">Lines {part.from} to {part.to}</span>
                  <span class="quiet small push">{capital([isCut(part) && 'not all of it is shown', ...counted(part)].filter(Boolean).join(', '))}</span></a></Hold>
              {/if}
              <div class="source"><Lines lines={part.lines} pattern={asked.lang ? '' : asked.pattern} ignoreCase={asked.ignore_case} />{#if !part.name}{#each part.told.flatMap(({ says, sites, more }) => [says, ...sites.map((site) => `${site.path}:${site.from}-${site.to} ${site.name}`), ...more]) as line, k (k)}<p class="quiet small">{line}</p>{/each}{/if}</div>
            </div>
          {/each}
        {/each}
        {#each found.rest as line, n (n)}<p class="quiet small">{line}</p>{/each}
      {:else if busy}<Nothing kind="loading" says="Asking forma" />
      {:else}<Nothing kind="empty" says="Forma searches any folder on this machine. When only a few functions are found it also knows who calls them and what they call: a click on one opens it." />{/if}
    </div>
  </section>
</div>

<style>
  form .field {
    flex: 1 1 290px;
  }
  form .glob {
    flex: 0 1 250px;
  }
  .rows > :global(*) {
    margin-inline: 8px;
  }
  .busy {
    opacity: 0.6;
  }
  h2 {
    margin: 20px 8px 6px;
    font-size: 12.5px;
  }
  .part {
    margin-bottom: 12px;
    border: 1px solid var(--line);
    border-radius: var(--radius-in);
    background: var(--well);
  }
  .name {
    display: flex;
    align-items: baseline;
    gap: 12px;
    padding: 8px 16px;
    border-radius: var(--radius-in);
  }
  b {
    font-weight: 500;
  }
  .source {
    padding: 6px 16px 12px;
    line-height: 1.35;
    overflow-wrap: anywhere;
  }
</style>
