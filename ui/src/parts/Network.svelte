<script lang="ts" module>
  /** Only the machine itself can switch; another device sees no button for it. */
  const here = ['127.0.0.1', 'localhost'].includes(location.hostname)
</script>

<script lang="ts">
  // Who can open these pages: this machine alone, or every device in the network that has the key.
  import { data } from '../lib/data.svelte.ts'
  import Icon from './Icon.svelte'
  type Told = { listen: 'loopback' | 'all'; wrong: string | null; links: string[]; qr: { side: number; path: string } | null }
  const ways = [
    { key: 'loopback', name: 'Loopback', address: '127.0.0.1' },
    { key: 'all', name: 'All', address: '0.0.0.0' },
  ] as const
  let told = $state.raw<Told | null>(null)
  let failed = $state('')
  let busy = $state(false)
  async function ask(path: string, body?: object) {
    const send = body && { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(body) }
    const answer = await fetch(`/api/${path}`, send || undefined).catch(() => null)
    const said = await answer?.json().catch(() => null)
    if (answer?.ok && said) [told, failed] = [said, '']
    else failed = said?.error ?? 'Officina does not answer.'
  }
  async function change(path: string, body: object) {
    busy = true
    await ask(path, body)
    busy = false
  }
  $effect(() => {
    if (here && data.network >= 0) ask('network')
  })
  const name = $derived(ways.find(({ key }) => key === told?.listen)?.name)
  const wrong = $derived(failed || told?.wrong)
</script>

{#if here}
  <button class="open" popovertarget="network" data-tip="Network: {name ?? ''}" aria-label="Network: {name ?? ''}">{#if told}<Icon name={told.listen} size={20} />{/if}</button>
  <!-- The addresses may have changed since it was last open. -->
  <div class="card menu" id="network" popover role="group" aria-label="Network" onbeforetoggle={(event) => event.newState === 'open' && ask('network')}>
    {#if told?.qr}
      {const quiet = 4}
      {const side = $derived(told.qr.side + 2 * quiet)}
      <svg class="qr" viewBox="{-quiet} {-quiet} {side} {side}" shape-rendering="crispEdges" role="img" aria-label="QR code of the address"><path d={told.qr.path} /></svg>
      <p class="code link">{told.links[0]}</p>
      {#each told.links.slice(1) as link (link)}<p class="code link other">{link}</p>{/each}
      <button class="pill tight" disabled={busy} onclick={() => change('network/forget', {})}>Forget all devices</button>
    {/if}
    {#if wrong}<p class="small wrong" role="alert">{wrong}</p>{/if}
    <div class="ways">
      {#each ways as { key, name, address } (key)}
        <button class="row" disabled={busy} aria-pressed={told?.listen === key} aria-current={told?.listen === key || undefined} onclick={() => change('network', { listen: key })}><Icon name={key} size={16} />{name}<span class="code quiet push">{address}</span></button>
      {/each}
    </div>
  </div>
{/if}

<style>
  .open {
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    border-radius: var(--radius-in);
    color: var(--ink-3);
  }
  .open:hover {
    color: var(--ink);
  }
  .menu {
    position: fixed;
    inset: auto auto 16px 54px;
    width: 272px;
    max-height: calc(100% - 32px);
    margin: 0;
    padding: 8px;
    overflow: auto;
    color: var(--ink);
  }
  /* Dark on white in both themes: not every phone reads it the other way round. */
  .qr {
    display: block;
    width: 100%;
    margin-bottom: 10px;
    border-radius: var(--radius-in);
    background: #fff;
    fill: #000;
  }
  .link {
    margin: 0 8px 6px;
    overflow-wrap: anywhere;
    user-select: all;
  }
  .other {
    color: var(--ink-3);
    font-size: 11.5px;
  }
  .pill {
    margin: 4px 8px 12px;
  }
  .wrong {
    margin: 4px 8px 12px;
    color: var(--red);
    overflow-wrap: anywhere;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    height: 36px;
    padding: 0 12px;
    border-radius: var(--radius-in);
  }
</style>
