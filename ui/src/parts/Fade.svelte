<script lang="ts">
  // How a line over time cools towards the past: from ash at its oldest end to its own colour at the newest. Every such line
  // takes it from here.
  let { id, from, to, colour = 'var(--ember)' }: { id: string; /** Where the oldest end is, and where the newest. */ from: number; to: number; colour?: string } = $props()
  /** Ember has a colour of its own for what is cooling; another tone is then halfway to ash, as that is. */
  const cooling = $derived(colour === 'var(--ember)' ? 'var(--warm)' : `color-mix(in srgb, var(--ash), ${colour})`)
</script>

<linearGradient {id} gradientUnits="userSpaceOnUse" x1={from} x2={to} y1="0" y2="0">
  <stop offset="0" stop-color="var(--ash)" /><stop offset=".7" stop-color={cooling} /><stop offset="1" stop-color={colour} />
</linearGradient>
