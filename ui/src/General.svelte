<script>
  import { getLocale, t } from './i18n.svelte.js'
  import { onMount } from 'svelte'
  import { api } from './api.js'
  import Choice from './Choice.svelte'
  import { createCapture, keyLabels } from './hotkey.js'
  import Row from './Row.svelte'
  import Switch from './Switch.svelte'

  let { settings, change, languages, job, pickLanguage } = $props()

  let microphones = $state([])
  let autostart = $state(false)
  let capture = $state(null)
  let problem = $state('')

  const missing = $derived(settings.microphone && !microphones.some((m) => m.id === settings.microphone))

  const name = (code) => languages.find((l) => l.code === code)?.[getLocale()] ?? code

  function chooseLanguage(e) {
    if (e.target.value) return change({ language: e.target.value })
    e.target.value = settings.language
    pickLanguage()
  }

  const refresh = async () => (microphones = await api.microphones())
  onMount(() => {
    refresh()
    api.getAutostart().then((v) => (autostart = v))
    return stop
  })

  function begin() {
    problem = ''
    capture = createCapture()
    api.pauseHotkey(true)
  }
  function stop() {
    if (!capture) return
    capture = null
    api.pauseHotkey(false)
  }
  async function take(e, kind) {
    if (!capture) return
    e.preventDefault()
    e.stopPropagation()
    if (kind === 'down' && e.code === 'Escape' && !e.metaKey && !e.ctrlKey && !e.altKey) return stop()
    const result = capture[kind](e)
    problem = result?.error ?? ''
    if (result?.hotkey) {
      stop()
      problem = (await change({ hotkey: result.hotkey })) ?? ''
    }
  }
  async function toggleAutostart(on) {
    try {
      await api.setAutostart(on)
    } catch (e) {
      problem = t('Автозапуск не изменён: {error}', { error: e })
    }
    autostart = await api.getAutostart()
  }
</script>

<svelte:window onkeydowncapture={(e) => take(e, 'down')} onkeyupcapture={(e) => take(e, 'up')} onblur={stop} />

<h1>{t('Основное')}</h1>

<div class="group">
  <Row title={t('Горячая клавиша')} hint={capture ? t('Нажмите сочетание или одну клавишу-модификатор. Esc: отмена.') : t('Работает в любом приложении.')}>
    <span class={['keys', { capture }]}>
      {#if capture}{t('Жду…')}{:else}{#each keyLabels(settings.hotkey) as key}<kbd>{key}</kbd>{/each}{/if}
    </span>
    <button class="plain" onclick={capture ? stop : begin}>{capture ? t('Отмена') : t('Изменить')}</button>
  </Row>
  {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
  <Row title={t('Как включается запись')} stack>
    <Choice
      label={t('Как включается запись')}
      value={settings.activation}
      onchange={(activation) => change({ activation })}
      options={[
        ['smart', t('Нажать или удерживать'), t('Короткое нажатие включает и выключает. Если держать, запись идёт до отпускания.')],
        ['hold', t('Только удерживать')],
        ['toggle', t('Только нажимать')],
      ]}
    />
  </Row>
  <Row title={t('Esc отменяет запись')} hint={t('Напечатанный за эту запись текст стирается.')}>
    <Switch label={t('Esc отменяет запись')} checked={settings.escapeCancels} onchange={(escapeCancels) => change({ escapeCancels })} />
  </Row>
</div>

<h2>{t('Распознавание')}</h2>
<div class="group">
  <Row title={t('Язык речи')} hint={job ? t('Скачивается: {name}', { name: `${name(job.code)}, ${Math.floor((job.done / job.total) * 100)}%` }) : t('За одну запись распознаётся один язык.')}>
    <select aria-label={t('Язык речи')} value={settings.language} onchange={chooseLanguage}>
      {#each settings.languages as code (code)}<option value={code}>{name(code)}</option>{/each}
      <hr />
      <option value="">{t('Добавить язык…')}</option>
    </select>
  </Row>
  <Row title={t('Микрофон')} hint={missing ? t('Выбранный микрофон не подключён, пишет системный.') : ''}>
    <select class="mic" aria-label={t('Микрофон')} value={settings.microphone ?? ''} onfocus={refresh} onchange={(e) => change({ microphone: e.target.value || null })}>
      <option value="">{t('Системный по умолчанию')}</option>
      {#each microphones as m (m.id)}<option value={m.id}>{m.name}</option>{/each}
      {#if missing}<option value={settings.microphone}>{t('Не подключён')}</option>{/if}
    </select>
  </Row>
</div>

<h2>{t('Вставка текста')}</h2>
<div class="group">
  <Row title={t('Когда появляется текст')} stack>
    <Choice
      label={t('Когда появляется текст')}
      value={settings.insertion}
      onchange={(insertion) => change({ insertion })}
      options={[
        ['live', t('Сразу, пока говорю'), t('Последние слова могут исправляться прямо в поле.')],
        ['sentences', t('По предложениям'), t('Печатаются только законченные предложения.')],
        ['atEnd', t('Целиком в конце'), t('Для терминала и полей, где исправления мешают.')],
      ]}
    />
  </Row>
  <Row title={t('Ждать возврата в приложение')} hint={t('Если во время диктовки перейти в другое приложение, текст вставится, когда вы вернётесь. Если выключить, он печатается там, где курсор.')}>
    <Switch label={t('Ждать возврата в приложение')} checked={settings.waitForReturn} onchange={(waitForReturn) => change({ waitForReturn })} />
  </Row>
  <Row title={t('Пробел в конце')} hint={t('Чтобы следующая диктовка не слиплась с этой.')}>
    <Switch label={t('Пробел в конце')} checked={settings.trailingSpace} onchange={(trailingSpace) => change({ trailingSpace })} />
  </Row>
</div>

<h2>{t('Система')}</h2>
<div class="group">
  <Row title={t('Язык приложения')}>
    <select aria-label={t('Язык приложения')} value={settings.uiLanguage} onchange={(e) => change({ uiLanguage: e.target.value })}>
      <option value="en" lang="en">English</option>
      <option value="ru" lang="ru">Русский</option>
    </select>
  </Row>
  <Row title={t('Запускать при входе в систему')}>
    <Switch label={t('Запускать при входе в систему')} checked={autostart} onchange={toggleAutostart} />
  </Row>
  {#if navigator.userAgent.includes('Mac')}
    <Row title={t('Показывать в Dock')} hint={t('Если выключить, «Диктор» останется только в строке меню.')}>
      <Switch label={t('Показывать в Dock')} checked={settings.showInDock} onchange={(showInDock) => change({ showInDock })} />
    </Row>
  {/if}
</div>

<style>
  .keys { display: flex; gap: 4px; align-items: center; }
  .capture { color: var(--accent); }
  kbd { padding: 4px 9px; border: 1px solid var(--line); border-bottom-width: 2px; border-radius: 6px; background: var(--field); font: inherit; font-weight: 600; }
  .problem { padding: 9px 14px; color: var(--accent); }
  .mic { width: 240px; }
</style>
