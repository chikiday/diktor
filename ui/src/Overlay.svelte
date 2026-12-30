<script>
  import { t } from './i18n.svelte.js'
  import { onMount } from 'svelte'

  let { look = 'flat', phase = 'recording', position = 'bottom', text = '', message = '', away = null, seconds = 0, language = 'en', scope } = $props()

  let canvas = $state()
  const KIND = { flat: 'trace', compact: 'bars', wide: 'ribbon', edge: 'trace' }

  const clock = $derived(`${Math.floor(seconds / 60)}:${String(Math.floor(seconds % 60)).padStart(2, '0')}`)
  // в плашку помещается только хвост текста
  const tail = $derived(text.length > 150 ? '…' + text.slice(-150).replace(/^\S*\s/, '') : text)

  onMount(() => {
    let id
    let drawn = 0
    const draw = () => {
      drawn = performance.now()
      if (canvas) scope.draw(canvas, KIND[look], 'rgba(255, 217, 160, 0.55)', '#ff7a55')
    }
    const loop = () => {
      draw()
      id = requestAnimationFrame(loop)
    }
    loop()
    // WebKit перестаёт выдавать кадры окну, которое считает закрытым; осциллограмма не должна замирать
    const backup = setInterval(() => performance.now() - drawn > 80 && draw(), 40)
    return () => {
      cancelAnimationFrame(id)
      clearInterval(backup)
    }
  })
</script>

{#snippet destination()}
  {#if away}<span class="away"><span aria-hidden="true">→</span> <b>{away}</b></span>{/if}
{/snippet}

<div class={['overlay', look, position, phase, { gone: away }]} role="status">
  {#if phase === 'error' || phase === 'notice'}
    <p class="error">{message}</p>
  {:else if look === 'wide'}
    <div class="row">
      <span class="dot"></span>
      <canvas bind:this={canvas}></canvas>
      {@render destination()}
      <span class="meta">{language.split(/[-_]/)[0].toUpperCase()}</span>
      <span class="meta">{clock}</span>
    </div>
    <p class={['text', { empty: !tail }]}><span>{tail || t('Говорите…')}</span></p>
  {:else}
    <canvas bind:this={canvas}></canvas>
    {@render destination()}
  {/if}
</div>

<style>
  .overlay {
    --ground: rgba(24, 31, 50, 0.94);
    box-sizing: border-box;
    color: #f6efe4;
    font: 14px/1.4 -apple-system, 'Segoe UI', sans-serif;
    background: var(--ground);
    box-shadow: 0 0 0 0.5px rgba(255, 255, 255, 0.16), 0 6px 20px rgba(10, 14, 26, 0.35);
  }
  canvas {
    display: block;
    width: 100%;
    height: 100%;
    min-width: 0;
    transition: opacity 0.2s;
  }
  .finishing canvas { opacity: 0.4; }
  /* появляется сразу, исчезает плавно */
  .hidden { opacity: 0; transform: translateY(8px); transition: opacity 0.18s ease, transform 0.18s ease; }
  .hidden.top { transform: translateY(-8px); }

  .flat { width: 340px; height: 30px; padding: 4px 16px; border-radius: 8px; }
  .compact { width: 126px; height: 38px; padding: 7px 18px; border-radius: 19px; }
  .wide { width: 100%; max-width: 620px; min-height: 104px; padding: 14px 18px; border-radius: 16px; }
  .edge { width: 100%; height: 44px; background: linear-gradient(to top, var(--ground), transparent); box-shadow: none; }
  .edge.top { background: linear-gradient(to bottom, var(--ground), transparent); }

  /* человек в другом приложении: рядом с осциллограммой видно, куда попадёт текст */
  .away { flex: none; display: flex; gap: 5px; max-width: 170px; font-size: 13px; line-height: 1.3; color: #ffd9a0; white-space: nowrap; }
  .away b { overflow: hidden; text-overflow: ellipsis; font-weight: 600; }
  .gone:is(.flat, .compact) { display: flex; align-items: center; gap: 12px; }
  .gone:is(.flat, .compact) canvas { flex: 1; width: 0; }
  .compact.gone { width: auto; }
  .compact.gone canvas { flex: 0 0 90px; }
  .edge { position: relative; }
  .edge .away { position: absolute; left: 50%; bottom: 10px; transform: translateX(-50%); padding: 2px 10px; border-radius: 8px; background: var(--ground); }
  .edge.top .away { top: 10px; bottom: auto; }

  .row { display: flex; align-items: center; gap: 12px; height: 36px; }
  .row canvas { flex: 1; width: 0; }
  .dot { flex: none; width: 9px; height: 9px; border-radius: 50%; background: #ff5a3c; }
  .finishing .dot { background: #ffd9a0; }
  .meta { flex: none; font-size: 12px; font-variant-numeric: tabular-nums; color: #c9c3ba; }
  .text {
    display: flex;
    flex-direction: column;
    justify-content: flex-end;
    height: 40px;
    margin: 8px 0 0;
    overflow: hidden;
  }
  /* короткий текст стоит сверху, длинный показывает последние строки */
  .text span { margin-bottom: auto; }
  .text.empty { color: #a9a6a3; }
  .error { margin: 0; align-self: center; }
  .wide:is(.error, .notice) { display: flex; min-height: 64px; }

  @media (prefers-reduced-motion: reduce) {
    .hidden, .hidden.top { transform: none; transition: opacity 0.18s; }
  }
</style>
