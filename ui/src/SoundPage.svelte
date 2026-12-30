<script>
  import { t } from './i18n.svelte.js'
  import { api } from './api.js'
  import Icon from './Icon.svelte'
  import Row from './Row.svelte'
  import Switch from './Switch.svelte'

  let { settings, change } = $props()

  const silent = $derived(!settings.soundStart && !settings.soundStop)
  const play = (cue, patch = {}) => {
    const s = { ...settings, ...patch }
    api.previewSound(s.soundTheme, cue, s.soundVolume)
  }
</script>

<h1>{t('Звук')}</h1>

<div class="group">
  <Row title={t('Сигнал в начале записи')} hint={t('Звучит, когда микрофон уже слушает.')}>
    <button class="icon" title={t('Послушать')} aria-label={t('Послушать')} onclick={() => play('start')}><Icon name="play" /></button>
    <Switch label={t('Сигнал в начале записи')} checked={settings.soundStart} onchange={(soundStart) => change({ soundStart })} />
  </Row>
  <Row title={t('Сигнал по окончании записи')}>
    <button class="icon" title={t('Послушать')} aria-label={t('Послушать')} onclick={() => play('stop')}><Icon name="play" /></button>
    <Switch label={t('Сигнал по окончании записи')} checked={settings.soundStop} onchange={(soundStop) => change({ soundStop })} />
  </Row>
</div>

<h2>{t('Звучание')}</h2>
<div class="group">
  <Row title={t('Сигнал')}>
    <select
      aria-label={t('Сигнал')}
      disabled={silent}
      value={settings.soundTheme}
      onchange={(e) => {
        change({ soundTheme: e.target.value })
        play('start', { soundTheme: e.target.value })
      }}
    >
      <option value="soft">{t('Мягкий')}</option>
      <option value="drop">{t('Капля')}</option>
      <option value="click">{t('Щелчок')}</option>
      <option value="chime">{t('Перезвон')}</option>
    </select>
  </Row>
  <Row title={t('Громкость')}>
    <input
      type="range" min="0" max="1" step="0.05" aria-label={t('Громкость')} disabled={silent}
      value={settings.soundVolume}
      onchange={(e) => {
        change({ soundVolume: +e.target.value })
        play('start', { soundVolume: +e.target.value })
      }}
    />
  </Row>
</div>
