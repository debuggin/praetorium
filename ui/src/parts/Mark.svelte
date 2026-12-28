<script lang="ts">
  // Marks of our own for praetorium and for the three apps: one line and its joints. The joint that glows is praetorium's.
  let { name, size = 18 }: { name: string; size?: number } = $props()
  const marks: Record<string, { line: string; joints: [number, number][] }> = {
    // Two lines that come together.
    claude: { line: 'M4 4.500C4 10 10 8 10 15.500M16 4.500C16 10 10 8 10 15.500', joints: [[4, 4.5], [16, 4.5], [10, 15.5]] },
    // Steps.
    codex: { line: 'M3.500 15.500H8V10h4.500V4.500H16.500', joints: [[3.5, 15.5], [16.5, 4.5]] },
    // A curve that leaves the ground.
    antigravity: { line: 'M3 15.500h4.500C13 15.500 11 6 16.500 5', joints: [[3, 15.5], [16.5, 5]] },
  }
  const mark = $derived(marks[name])
</script>

{#if name === 'praetorium'}
  <svg width={size} height={size} viewBox="0 0 20 20" fill="none" aria-hidden="true">
    <!-- A banner on its pole. -->
    <path d="M3.400 4H16.600M5.400 4V16.400L10 13.600L14.600 16.400V4" stroke="var(--ink)" stroke-width="1.700" stroke-linecap="round" stroke-linejoin="round" />
    <circle cx="10" cy="8.800" r="4" fill="var(--ember)" opacity=".24" /><circle cx="10" cy="8.800" r="2.200" fill="var(--ember)" />
  </svg>
{:else}
  <svg width={size} height={size} viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.500" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
    {#if mark}
      <path d={mark.line} />{#each mark.joints as [x, y] (x + y * 20)}<circle cx={x} cy={y} r="1.900" fill="currentColor" stroke="none" />{/each}
    {:else}<circle cx="10" cy="10" r="5" stroke-dasharray="2.500 2.700" />{/if}
  </svg>
{/if}

<style>
  svg {
    flex: none;
  }
</style>
