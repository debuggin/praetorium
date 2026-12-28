<script lang="ts">
  // A number that goes from its old value to the new one. The first value is there at once.
  import { untrack } from 'svelte'
  import { Tween } from 'svelte/motion'
  import { eased, lasts } from '../lib/move.ts'
  let { of, digits = 0 }: { of: number; digits?: number } = $props()
  const now = new Tween(untrack(() => of), { duration: 0 })
  let seen = false
  $effect(() => {
    // A count that has just been loaded is no change of the count.
    void now.set(of, { duration: seen && untrack(() => now.target) ? lasts('travel') : 0, easing: eased })
    seen = true
  })
  const format = $derived(new Intl.NumberFormat('en-GB', { maximumFractionDigits: digits, minimumFractionDigits: digits }))
</script>

{format.format(now.current)}
