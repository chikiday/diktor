<script>
  import { t } from './i18n.svelte.js'
  import { onMount } from 'svelte'
  import Overlay from './Overlay.svelte'
  import Row from './Row.svelte'
  import { fakeSpeech, Scope } from './scope.js'
  import Switch from './Switch.svelte'

  let { settings, change } = $props()

  const LOOKS = [
    ['flat', 'Плоская', 'Тонкая полоска с формой волны'],
    ['compact', 'Компактная', 'Капсула со столбиками'],
    ['wide', 'Широкая', 'Лента громкости, текст и время'],
    ['edge', 'Линия', 'Во всю ширину экрана'],
  ]
  // у каждой карточки своя осциллограмма: они рисуются независимо
  const scopes = Object.fromEntries(LOOKS.map(([look]) => [look, new Scope()]))

  onMount(() => {
    const id = setInterval(() => {
      const frame = fakeSpeech(performance.now() / 1000)
      for (const scope of Object.values(scopes)) scope.push(frame)
    }, 32)
    return () => clearInterval(id)
  })
</script>

<h1>{t('Плашка')}</h1>

<div class="group">
  <Row title={t('Показывать во время записи')} hint={t('Сообщения об ошибках видны всегда.')}>
    <Switch label={t('Показывать во время записи')} checked={settings.overlay} onchange={(overlay) => change({ overlay })} />
  </Row>
  <Row title={t('Место на экране')}>
    <select aria-label={t('Место на экране')} disabled={!settings.overlay} value={settings.overlayPosition} onchange={(e) => change({ overlayPosition: e.target.value })}>
      <option value="bottom">{t('Внизу')}</option>
      <option value="top">{t('Вверху')}</option>
    </select>
  </Row>
</div>

<h2>{t('Вид')}</h2>
<div class={['looks', { off: !settings.overlay }]} role="radiogroup" aria-label={t('Вид плашки')}>
  {#each LOOKS as [look, name, hint] (look)}
    <label class={{ on: settings.overlayStyle === look }}>
      <input type="radio" name="look" disabled={!settings.overlay} checked={settings.overlayStyle === look} onchange={() => change({ overlayStyle: look })} />
      <div class="stage {look} {settings.overlayPosition}">
        <Overlay {look} position={settings.overlayPosition} scope={scopes[look]} seconds={14} language={settings.language} text={t('Напиши, что встреча переносится на четверг')} />
      </div>
      <span class="name">{t(name)}</span>
      <span class="quiet">{t(hint)}</span>
    </label>
  {/each}
</div>

<style>
  .looks { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; }
  .off { opacity: 0.55; }
  label { position: relative; display: grid; padding: 8px 8px 10px; border: 1px solid var(--line); border-radius: 12px; background: var(--panel); transition: background 0.12s, border-color 0.12s; }
  label:hover:not(:has(:disabled)):not(.on) { border-color: var(--quiet); background: var(--hover); }
  label.on { border-color: var(--accent); box-shadow: 0 0 0 1px var(--accent); }
  label:has(:focus-visible) { outline: 2px solid var(--focus); outline-offset: 3px; }
  input { position: absolute; opacity: 0; }
  .stage { display: flex; align-items: center; justify-content: center; height: 132px; padding: 0 14px; margin-bottom: 8px; border-radius: 7px; overflow: hidden; background: linear-gradient(160deg, #b9c6d6, #d9cfc4); }
  .stage.edge { padding: 0; align-items: flex-end; }
  .stage.edge.top { align-items: flex-start; }
  .name { padding: 0 4px; font-weight: 600; }
  .quiet { padding: 0 4px; }
</style>
