<script lang="ts" module>
  /** Only the machine itself can switch; another device sees no button for it. */
  const here = ['127.0.0.1', 'localhost'].includes(location.hostname)
</script>

<script lang="ts">
  // Who can open these pages: this machine alone, or every device in the network that has the key.
  import { api, data } from '../lib/data.svelte.ts'
  import { phone } from '../lib/phone.ts'
  import Icon from './Icon.svelte'
  type Told = { listen: 'loopback' | 'all'; wrong: string | null; links: { address: string; url: string; qr: { side: number; path: string } | null }[] }
  const ways = [
    { key: 'loopback', name: 'Loopback', address: '127.0.0.1' },
    { key: 'all', name: 'All', address: '0.0.0.0' },
  ] as const
  let told = $state.raw<Told | null>(null)
  let failed = $state('')
  let busy = $state(false)
  /** The address that is shown, where the machine has several; else the first, which is most likely right. */
  let chosen = $state('')
  const link = $derived(told?.links.find(({ address }) => address === chosen) ?? told?.links[0])
  async function ask(path: string, body?: object) {
    const send = body && { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(body) }
    const answer = await fetch(api(path), send || undefined).catch(() => null)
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
    {#if phone.current}<div class="top"><h2>Network</h2><button class="shut" popovertarget="network" popovertargetaction="hide" aria-label="Close"><Icon name="close" /></button></div>{/if}
    {#if link?.qr}
      {const quiet = 4}
      {const side = $derived(link.qr.side + 2 * quiet)}
      <svg class="qr" viewBox="{-quiet} {-quiet} {side} {side}" shape-rendering="crispEdges" role="img" aria-label="QR code of the address"><path d={link.qr.path} /></svg>
    {/if}
    <div class="rest">
      {#if link}
        <p class="code link">{link.url}</p>
        {#if told!.links.length > 1}
          <div class="addresses" role="group" aria-label="Address of this machine">{#each told!.links as { address } (address)}<button class="pill tight" aria-pressed={address === link.address} onclick={() => (chosen = address)}>{address}</button>{/each}</div>
        {/if}
        <button class="pill tight" disabled={busy} onclick={() => change('network/forget', {})}>Forget all devices</button>
      {/if}
      {#if wrong}<p class="small wrong" role="alert">{wrong}</p>{/if}
      <div class="ways">
        {#each ways as { key, name, address } (key)}
          <button class="row" disabled={busy} aria-pressed={told?.listen === key} aria-current={told?.listen === key || undefined} onclick={() => change('network', { listen: key })}><Icon name={key} size={16} />{name}<span class="code quiet push">{address}</span></button>
        {/each}
      </div>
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
  /* Lower than all of it can be, it scrolls, with the same room at both sides. */
  @media (max-height: 460px) {
    .menu {
      scrollbar-gutter: stable both-edges;
    }
  }
  .menu:popover-open {
    display: flex;
    flex-direction: column;
  }
  /* Dark on white in both themes: not every phone reads it the other way round. In a low window it gives way, and stays in
     the middle. */
  .qr {
    flex: 0 1 254px;
    width: 100%;
    min-height: 160px;
    margin-bottom: 10px;
    border-radius: var(--radius-in);
    background: #fff;
    fill: #000;
  }
  .rest {
    flex: none;
    text-align: center;
  }
  .link {
    margin: 0 8px 6px;
    overflow-wrap: anywhere;
    user-select: all;
  }
  .addresses {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 6px;
    margin: 6px 0;
  }
  .rest > .pill {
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
  /* On a phone the code has the page: as wide as that is, or as high where it lies on its side. */
  @media (max-width: 640px), (max-height: 500px) and (pointer: coarse) {
    .top {
      display: flex;
      flex: none;
      align-items: center;
      justify-content: space-between;
      height: 48px;
    }
    .shut {
      display: grid;
      place-items: center;
      width: 44px;
      height: 44px;
      margin-right: -10px;
      color: var(--ink-2);
    }
    .qr {
      flex: none;
      aspect-ratio: 1;
      min-height: 0;
    }
    .ways {
      margin-top: 8px;
    }
  }
  @media (min-width: 641px) and (max-height: 500px) and (pointer: coarse) {
    .menu:popover-open:has(.qr) {
      display: grid;
      grid-template: 48px minmax(0, 1fr) / auto minmax(0, 1fr);
      column-gap: 24px;
    }
    .qr {
      grid-row: 1 / -1;
      width: auto;
      height: 100%;
      margin: 0;
    }
    .rest {
      overflow: auto;
    }
  }
</style>
