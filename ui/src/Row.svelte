<script>
  let { title, hint = '', stack = false, children } = $props()
</script>

<div class={['row', { stack }]}>
  <div class="label">
    <div>{title}</div>
    {#if hint}<div class="quiet">{hint}</div>{/if}
  </div>
  <div class="control">{@render children()}</div>
</div>

<style>
  .row { display: flex; align-items: center; justify-content: space-between; gap: 20px; padding: 11px 14px; }
  .stack { flex-direction: column; align-items: stretch; gap: 10px; }
  .label { min-width: 0; }
  .control { flex: none; display: flex; align-items: center; gap: 8px; max-width: 100%; }
  .stack .control { flex: auto; }
</style>
