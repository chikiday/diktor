<script>
  let { checked, label, onchange } = $props()
</script>

<button type="button" role="switch" aria-checked={checked} aria-label={label} onclick={() => onchange(!checked)}><i></i></button>

<style>
  button { position: relative; width: 38px; height: 22px; padding: 0; border: 0; border-radius: 11px; background: var(--quiet); }
  button:hover { filter: brightness(1.08); }
  button[aria-checked='true'] { background: var(--accent); }
  i { position: absolute; top: 2px; left: 2px; width: 18px; height: 18px; border-radius: 50%; background: #fff; transition: transform 0.15s; }
  button[aria-checked='true'] i { transform: translateX(16px); }
</style>
