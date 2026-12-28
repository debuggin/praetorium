<script lang="ts" module>
  // Drawn for officina, on a grid of 20.
  const paths: Record<string, string> = {
    start: 'M3 9.5 10 3.5l7 6M5 8.5V16h10V8.5M8.5 16v-4h3v4',
    tasks: 'M3.5 5h2M3.5 10h2M3.5 15h2M8.5 5h8M8.5 10h8M8.5 15h5',
    graph: 'M5.5 10 14 4.8M5.5 10l8.500 5.200M4 10m-2 0a2 2 0 1 0 4 0a2 2 0 1 0-4 0M16 4m-2 0a2 2 0 1 0 4 0a2 2 0 1 0-4 0M16 16m-2 0a2 2 0 1 0 4 0a2 2 0 1 0-4 0',
    objects: 'M3 4h5.500v4H3zM11.500 12H17v4h-5.500zM5.750 8v6h5.750M8.500 6h5.750v6',
    progress: 'M3 3.500V16.500H17M5.500 7l3.500 3 3-2 4.500 5',
    memories: 'M4.500 3.500h11v13h-11zM7.500 7.500h5M7.500 10.500h5M7.500 13.500h2.500',
    code: 'M7 5.500 2.500 10 7 14.500M13 5.500 17.500 10 13 14.500M11.300 4 8.700 16',
    agents: 'M10 7m-3 0a3 3 0 1 0 6 0a3 3 0 1 0-6 0M3.500 16.500c.6-3.400 3-5 6.500-5s5.900 1.600 6.500 5',
    usage: 'M4.500 15.500a7.500 7.500 0 1 1 11 0M10 10.500l3.200-3.700M10 10.500m-1 0a1 1 0 1 0 2 0a1 1 0 1 0-2 0',
    history: 'M3.500 10a6.500 6.500 0 1 0 2-4.700M3.500 3.500v3h3M10 6.500V10l2.700 1.800',
    search: 'M9 9m-5.500 0a5.500 5.500 0 1 0 11 0a5.500 5.500 0 1 0-11 0M13.200 13.200 17 17',
    light: 'M10 10m-3.200 0a3.200 3.200 0 1 0 6.400 0a3.200 3.200 0 1 0-6.400 0M10 2.500v1.500M10 16v1.500M2.500 10H4M16 10h1.500M4.700 4.700l1 1M14.300 14.300l1 1M4.700 15.300l1-1M14.300 5.700l1-1',
    dark: 'M16.500 11.800A7 7 0 0 1 8.200 3.500a7 7 0 1 0 8.300 8.300z',
    system: 'M3 4.500h14v9.500H3zM7.500 17h5M10 14v3',
    more: 'M12 3.500h4.500V8M16.500 3.500 11.500 8.500M8 16.500H3.500V12M3.500 16.500l5-5',
    less: 'M16.500 8H12V3.500M12 8l5-5M3.500 12H8v4.500M8 12l-5 5',
    copy: 'M7 7V4.500a1 1 0 0 1 1-1h7.500a1 1 0 0 1 1 1V12a1 1 0 0 1-1 1H13M4.500 7H12a1 1 0 0 1 1 1v7.500a1 1 0 0 1-1 1H4.500a1 1 0 0 1-1-1V8a1 1 0 0 1 1-1z',
    done: 'M4 10.500l4 4L16.500 6',
    close: 'M5 5l10 10M15 5 5 15',
  }
</script>

<script lang="ts">
  let { name, size = 18 }: { name: string; size?: number } = $props()
</script>

<svg width={size} height={size} viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
  <path d={paths[name]} />
</svg>
