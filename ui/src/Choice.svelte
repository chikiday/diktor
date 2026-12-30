<script>
  /** options: [[значение, название, пояснение?], …] */
  let { value, options, label, onchange } = $props()
  const id = $props.id()
</script>

<div role="radiogroup" aria-label={label}>
  {#each options as [option, name, hint] (option)}
    <label>
      <input type="radio" name={id} checked={value === option} onchange={() => onchange(option)} />
      <span>{name}{#if hint}<span class="quiet">{hint}</span>{/if}</span>
    </label>
  {/each}
</div>

<style>
  div { display: grid; gap: 12px; width: 100%; }
  label { display: flex; gap: 9px; align-items: flex-start; margin: -5px -8px; padding: 5px 8px; border-radius: 7px; transition: background 0.12s; }
  label:hover { background: var(--hover); }
  input { margin: 2px 0 0; accent-color: var(--accent); }
  .quiet { display: block; }
</style>
