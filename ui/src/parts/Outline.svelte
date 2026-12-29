<script lang="ts">
  // The board on the screen it is meant for, while it is arranged: praetorium itself in a frame that has the size of that
  // screen and is only drawn smaller, as large as there is room for. So it is not like the picture there, it is that
  // picture, and the browser itself tells where on it the pointer is.
  import { boards, OUTLINE } from '../lib/boards.svelte.ts'
  import { drawnAt, hasBar, isWidget, type Screen } from '../lib/screens.ts'
  import { touch } from '../lib/phone.ts'
  let { screen }: { screen: Screen } = $props()
  let width = $state(0)
  let height = $state(0)
  /** The address whose page has taken over the arrangement. */
  let shown = $state('')
  let frame = $state<HTMLIFrameElement>()
  const scale = $derived(width && height ? drawnAt([screen.width, screen.height], [width - 2, height - 2]) : 0)
  // Of its own address only what hides names goes with it. On a monitor the board has a window of its own, without a bar.
  const only = new URLSearchParams(location.search).get('private') === '1' ? ['private=1'] : []
  const asked = $derived([...only, ...(hasBar(screen) || isWidget(screen) ? [] : ['app=1'])].join('&'))
  const address = $derived(`${location.pathname}${asked && '?' + asked}#/${isWidget(screen) ? 'widget' : 'board'}/${boards.id}`)
  // What one takes hold of stays as large as a finger, or a pointer, needs it, however small the screen is drawn.
  const grow = $derived(scale ? Math.max(1, (touch ? 44 : 24) / 44 / scale) : 1)
  $effect(() => {
    if (shown === address && boards.below) boards.below.grow = grow
  })
  function begin() {
    boards.below = (frame!.contentWindow as Window & { praetorium?: typeof boards }).praetorium ?? null
    boards.below?.lie(boards)
    shown = boards.below ? address : ''
  }
  $effect(() => () => (boards.below = null))
</script>

<div class="around" bind:clientWidth={width} bind:clientHeight={height}>
  <div class="screen" style:width="{screen.width * scale + 2}px" style:height="{screen.height * scale + 2}px">
    {#key address}
      <iframe bind:this={frame} name={OUTLINE} title="The board on {screen.name}" src={address} onload={begin} class={{ shown: shown === address }}
        style:width="{screen.width}px" style:height="{screen.height}px" style:scale={scale}></iframe>
    {/key}
  </div>
</div>

<style>
  .around { height: 100%; display: grid; place-items: center; overflow: hidden }
  .screen { overflow: hidden; border: 1px solid var(--line-strong); border-radius: 8px }
  iframe { display: block; border: 0; transform-origin: 0 0; opacity: 0; transition: opacity var(--quick) }
  .shown { opacity: 1 }
</style>
