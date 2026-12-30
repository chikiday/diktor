<script>
  import { setLocale, t } from './i18n.svelte.js'
  import { listen } from '@tauri-apps/api/event'
  import { onMount } from 'svelte'
  import { api } from './api.js'
  import DictionaryPage from './DictionaryPage.svelte'
  import General from './General.svelte'
  import Icon from './Icon.svelte'
  import LanguagePicker from './LanguagePicker.svelte'
  import HistoryPage from './HistoryPage.svelte'
  import OverlayPage from './OverlayPage.svelte'
  import PermissionsPage from './PermissionsPage.svelte'
  import SoundPage from './SoundPage.svelte'

  const PAGES = [
    ['general', 'Основное', General],
    ['overlay', 'Плашка', OverlayPage],
    ['sound', 'Звук', SoundPage],
    ['dictionary', 'Словарь', DictionaryPage],
    ['history', 'История', HistoryPage],
    ['permissions', 'Разрешения', PermissionsPage],
  ]

  let page = $state('general')
  let picking = $state(false)
  let languages = $state.raw([])
  let job = $state(null)
  let languageError = $state('')
  let settings = $state.raw(null)
  let access = $state({ microphone: 'granted', accessibility: 'granted' })
  let failure = $state('')

  const Page = $derived(PAGES.find(([id]) => id === page)?.[2] ?? General)
  const blocked = $derived(access.microphone !== 'granted' || access.accessibility !== 'granted')

  /** Сохраняет изменение; возвращает текст ошибки, если не вышло. */
  async function change(patch) {
    const before = settings
    settings = { ...settings, ...patch }
    failure = ''
    try {
      await api.setSettings(settings)
    } catch (e) {
      settings = before
      if (!('hotkey' in patch) && !('dictionary' in patch)) failure = String(e)
      return String(e)
    }
  }

  $effect.pre(() => {
    if (settings) setLocale(settings.uiLanguage)
  })

  const load = async () => {
    ;[settings, languages] = await Promise.all([api.getSettings(), api.languages()])
  }
  /** «languages» — не экран, а окно со списком языков поверх «Основного». */
  function go(to) {
    page = to === 'languages' ? 'general' : to
    picking = to === 'languages'
  }
  async function addLanguage(code) {
    languageError = ''
    const language = languages.find((l) => l.code === code)
    if (!language.ready) job = { code, done: 0, total: language.bytes }
    try {
      await api.addLanguage(code)
      if (language.ready) picking = false
    } catch (e) {
      job = null
      languageError = String(e)
    }
  }
  function ended({ code, error }) {
    if (job?.code === code) job = null
    languageError = error ?? ''
    // окно закрывается, только если язык добавлен, а не отменён
    if (error) picking = true
    else load().then(() => settings.language === code && (picking = false))
  }
  const check = async () => (access = await api.permissions())

  onMount(() => {
    go(location.hash.slice(1) || 'general')
    load()
    check()
    // система не сообщает о выданных разрешениях
    const id = setInterval(check, 1500)
    const offs = [
      listen('settings:page', ({ payload }) => go(payload)),
      listen('settings:changed', load),
      listen('language:progress', ({ payload }) => (job = payload)),
      listen('language:ended', ({ payload }) => ended(payload)),
    ]
    return () => {
      clearInterval(id)
      offs.forEach((off) => off.then((f) => f()))
    }
  })
</script>

<div class="window">
  <nav data-tauri-drag-region>
    {#if settings}{#each PAGES as [id, name] (id)}
      <button aria-current={page === id ? 'page' : undefined} onclick={() => (page = id)}>
        <Icon name={id} /><span>{t(name)}</span>{#if id === 'permissions' && blocked}<i title={t('Нужно ваше внимание')}></i>{/if}
      </button>
    {/each}{/if}
  </nav>
  <div class="drag" data-tauri-drag-region></div>
  <main>
    {#if failure}<p class="failure" role="alert">{failure}</p>{/if}
    {#if settings}
      {#key page}<Page {settings} {change} {access} {languages} {job} pickLanguage={() => { languageError = ''; picking = true }} />{/key}
    {/if}
  </main>
</div>

{#if settings}
  <LanguagePicker bind:open={picking} {settings} {languages} {job} error={languageError} onadd={addLanguage} />
{/if}

<style>
  .window { display: grid; grid-template-columns: 178px 1fr; height: 100vh; }
  nav { display: flex; flex-direction: column; gap: 2px; padding: 48px 10px 10px; background: var(--side); border-right: 1px solid var(--line); }
  nav button { transition: none; display: flex; align-items: center; gap: 9px; padding: 7px 10px; color: var(--quiet); border: 0; border-radius: 7px; background: none; text-align: left; }
  nav button span { flex: 1; color: var(--ink); }
  nav button:hover { background: var(--ground); }
  nav button:hover, nav button[aria-current] { color: var(--accent); }
  nav button[aria-current] { background: var(--tint); font-weight: 600; }
  nav i { width: 8px; height: 8px; border-radius: 50%; background: var(--accent); }
  .drag { position: fixed; inset: 0 0 auto 178px; height: 28px; }
  main { padding: 40px 28px 32px; overflow-y: auto; }
  main > :global(*) { max-width: 640px; }
  .failure { margin-bottom: 14px; padding: 9px 14px; border-radius: 8px; background: var(--tint); }
</style>
