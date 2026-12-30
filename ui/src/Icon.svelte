<script>
  let { name, size = 18 } = $props()

  // контурные, сетка 20×20, толщина 1.5
  const SHAPES = {
    general: 'M3 6h7m4 0h3M3 14h3m4 0h7M12 4v4M8 12v4',
    overlay: 'M5 5h10a3 3 0 0 1 3 3v4a3 3 0 0 1-3 3H5a3 3 0 0 1-3-3V8a3 3 0 0 1 3-3ZM6 9.5v1M8.7 8v4M11.3 7.5v5M14 9v2',
    sound: 'M3 8v4h3l4 3.5v-11L6 8H3ZM13 7.5a3.5 3.5 0 0 1 0 5M15.2 5a7 7 0 0 1 0 10',
    dictionary: 'M4 15.5V4.5A1.5 1.5 0 0 1 5.5 3H16v14H5.5A1.5 1.5 0 0 1 4 15.5ZM4 15.5A1.5 1.5 0 0 1 5.5 14H16M7.5 6.5h5',
    history: 'M3.3 8A7 7 0 1 1 3 10.5M3 4.5V8h3.5M10 6.5V10l2.5 1.8',
    permissions: 'M10 2.5 16 5v4.5c0 3.7-2.5 6.6-6 8-3.5-1.4-6-4.3-6-8V5l6-2.5ZM7.5 10l1.8 1.8L12.7 8.3',
    copy: 'M8 7h7.5A1.5 1.5 0 0 1 17 8.5V16a1.5 1.5 0 0 1-1.5 1.5H8A1.5 1.5 0 0 1 6.5 16V8.5A1.5 1.5 0 0 1 8 7ZM13.5 7V4.5A1.5 1.5 0 0 0 12 3H4.5A1.5 1.5 0 0 0 3 4.5V12a1.5 1.5 0 0 0 1.5 1.5h2',
    trash: 'M3.5 5.5h13M7.5 5.5V4A1 1 0 0 1 8.5 3h3a1 1 0 0 1 1 1v1.5M5 5.5l.7 10A1.5 1.5 0 0 0 7.2 17h5.6a1.5 1.5 0 0 0 1.5-1.5l.700-10M8.3 8.5v5M11.7 8.5v5',
    close: 'M5 5l10 10M15 5 5 15',
    download: 'M10 3.5v9M6 9l4 4 4-4M4 16.5h12',
    check: 'm4 10.5 4 4 8-9',
    search: 'M9 3.5a5.5 5.5 0 1 1 0 11 5.5 5.5 0 0 1 0-11ZM13 13l4 4',
    plus: 'M10 4v12M4 10h12',
    play: 'M6.5 4.2v11.6L16 10 6.5 4.2Z',
    chevron: 'm7.5 5 5 5-5 5',
  }
</script>

<svg width={size} height={size} viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
  <path d={SHAPES[name]} />
</svg>

<style>
  svg { flex: none; display: block; }
</style>
