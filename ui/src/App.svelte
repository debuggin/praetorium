<script lang="ts">
  import { data } from './lib/data.svelte.ts'
  import { go, route, to } from './lib/route.svelte.ts'
  import { count } from './lib/words.ts'
  import Icon from './parts/Icon.svelte'
  import Loom from './parts/Loom.svelte'
  import Search from './parts/Search.svelte'
  import Agents from './views/Agents.svelte'
  import Code from './views/Code.svelte'
  import History from './views/History.svelte'
  import Links from './views/Links.svelte'
  import Memories from './views/Memories.svelte'
  import Objects from './views/Objects.svelte'
  import Progress from './views/Progress.svelte'
  import Start from './views/Start.svelte'
  import Tasks from './views/Tasks.svelte'

  const views = [
    { key: 'start', name: 'Start', view: Start },
    { key: 'agents', name: 'Agents', view: Agents },
    { key: 'history', name: 'History', view: History },
    { key: 'tasks', name: 'Tasks', view: Tasks },
    { key: 'graph', name: 'Graph', view: Links },
    { key: 'progress', name: 'Progress', view: Progress },
    { key: 'objects', name: 'Objects', view: Objects },
    { key: 'memories', name: 'Memories', view: Memories },
    { key: 'code', name: 'Code', view: Code },
  ]
  const now = $derived(views.find((view) => view.key === route.view) ?? views[0])
  let searching = $state(false)
  let theme = $state(localStorage.getItem('theme') ?? (matchMedia('(prefers-color-scheme: light)').matches ? 'light' : 'dark'))
  $effect(() => {
    document.documentElement.dataset.theme = theme
    localStorage.setItem('theme', theme)
  })
  $effect(() => {
    document.title = `${now.name}, Officina`
  })
  data.follow()

  const running = $derived(data.live.filter((agent) => agent.state === 'running').length)
  const reading = $derived(data.state?.reading.total ? data.state.reading : null)

  function key(event: KeyboardEvent) {
    const typing = event.target instanceof HTMLElement && event.target.matches('input, select, textarea')
    if ((event.key === 'k' && (event.ctrlKey || event.metaKey)) || (event.key === '/' && !typing)) {
      event.preventDefault()
      searching = true
    } else if (!typing && !event.ctrlKey && !event.metaKey && !event.altKey && views[Number(event.key) - 1]) {
      go(to(views[Number(event.key) - 1].key))
    }
  }
</script>

<svelte:window onkeydown={key} />

<div class="shell">
  <nav class="card" aria-label="Views">
    <a class="brand" href="#/start">
      <img src="/icon.svg" alt="" width="28" height="28" />
      <span>Officina</span>
    </a>
    {#each views as { key, name }, n (key)}
      <a class="way" href="#/{key}" aria-current={now.key === key ? 'page' : undefined} title="{name}, key {n + 1}">
        <Icon name={key} /><span>{name}</span>
        {#if key === 'agents' && running}<b class="now">{running}</b>{/if}
      </a>
    {/each}
    <div class="foot small quiet">
      {#if reading}
        <p>Reading what agents wrote: {count(reading.done)} of {count(reading.total)} files</p>
        <progress max={reading.total} value={reading.done}></progress>
      {/if}
      {#if data.state?.wrong.length}
        <details>
          <summary>{data.state.wrong.length} could not be read</summary>
          {#each data.state.wrong.slice(0, 5) as wrong (wrong)}<p class="wrong">{wrong}</p>{/each}
        </details>
      {/if}
      <button class="way" onclick={() => (theme = theme === 'dark' ? 'light' : 'dark')}>
        <Icon name={theme === 'dark' ? 'light' : 'dark'} /><span>{theme === 'dark' ? 'Light' : 'Dark'}</span>
      </button>
    </div>
  </nav>
  <div class="main">
    <header>
      <button class="command" onclick={() => (searching = true)}>
        <Icon name="search" size={16} /><span>Search tasks, memories, agents and calls</span><kbd>Ctrl K</kbd>
      </button>
      <Loom />
    </header>
    {#if data.gone}<p class="gone">Officina has stopped or cannot be reached. What you see is as it was; it goes on by itself once it runs again.</p>{/if}
    <main>
      {#key now.key}<now.view />{/key}
    </main>
  </div>
</div>
{#if searching}<Search close={() => (searching = false)} />{/if}

<style>
  .shell {
    display: grid;
    grid-template-columns: 188px minmax(0, 1fr);
    gap: 14px;
    height: 100%;
    padding: 14px;
  }
  nav {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 14px 10px 10px;
    min-height: 0;
    overflow: auto;
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 2px 8px 16px;
    font-size: 19px;
    font-weight: 500;
    letter-spacing: -0.02em;
  }
  .way {
    display: flex;
    align-items: center;
    gap: 11px;
    width: 100%;
    height: 36px;
    padding: 0 11px;
    border-radius: 12px;
    border: 1px solid transparent;
    color: var(--ink-2);
  }
  .way:hover {
    color: var(--ink);
    background: var(--raised);
  }
  .way[aria-current] {
    color: var(--ink);
    border-color: var(--line-strong);
    background: linear-gradient(100deg, color-mix(in srgb, var(--wool) 30%, transparent), transparent 85%);
  }
  .now {
    margin-left: auto;
    min-width: 22px;
    padding: 1px 6px;
    border-radius: 99px;
    background: var(--ember);
    color: #1a0b05;
    font-size: 12px;
    font-weight: 600;
    text-align: center;
  }
  :root[data-theme='light'] .now {
    color: #fff;
  }
  .foot {
    margin-top: auto;
    padding-top: 12px;
  }
  .foot p,
  .foot details {
    padding: 0 10px 8px;
  }
  .wrong {
    overflow-wrap: anywhere;
  }
  progress {
    display: block;
    width: calc(100% - 20px);
    height: 4px;
    margin: 0 10px 10px;
    accent-color: var(--ember);
  }
  .main {
    display: flex;
    flex-direction: column;
    gap: 14px;
    min-width: 0;
    min-height: 0;
  }
  header {
    display: flex;
    align-items: center;
    gap: 22px;
  }
  .command {
    display: flex;
    align-items: center;
    gap: 10px;
    flex: 0 1 440px;
    height: 42px;
    padding: 0 8px 0 16px;
    border: 1px solid var(--line);
    border-radius: 99px;
    background: linear-gradient(180deg, var(--raised), var(--card));
    color: var(--ink-3);
  }
  .command:hover {
    border-color: var(--line-strong);
  }
  kbd {
    margin-left: auto;
    padding: 3px 10px;
    border: 1px solid var(--line);
    border-radius: 99px;
    background: var(--well);
    font: 11.5px var(--mono);
    white-space: nowrap;
  }
  .gone {
    padding: 9px 16px;
    border: 1px solid var(--ember);
    border-radius: 14px;
  }
  main {
    flex: 1;
    min-height: 0;
  }
  @media (max-width: 900px) {
    .shell {
      grid-template-columns: 58px minmax(0, 1fr);
    }
    .way span,
    .brand span,
    .now,
    .foot p,
    .foot details {
      display: none;
    }
    .way {
      padding: 0 9px;
    }
    .brand {
      padding: 2px 4px 14px;
    }
  }
</style>
