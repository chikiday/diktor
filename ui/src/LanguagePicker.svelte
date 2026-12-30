<script>
  import { api } from './api.js'
  import Icon from './Icon.svelte'
  import { getLocale, t } from './i18n.svelte.js'

  /** `job`: { code, done, total } пока язык скачивается. */
  let { open = $bindable(), settings, languages, job, error, onadd } = $props()

  let dialog = $state()
  let query = $state('')

  $effect(() => {
    if (open && !dialog.open) {
      query = ''
      dialog.showModal()
    } else if (!open && dialog.open) dialog.close()
  })

  // «ё» и «е» при поиске не различаются
  const plain = (s) => s.toLowerCase().replaceAll('\u0451', '\u0435')
  /** Название на самом языке: «Deutsch». */
  function own(code) {
    try {
      const tag = code.replace('_', '-').split('-')[0]
      const name = new Intl.DisplayNames([tag], { type: 'language', fallback: 'none' }).of(tag)
      return name ? name[0].toLocaleUpperCase(tag) + name.slice(1) : ''
    } catch {
      return ''
    }
  }
  // для редких языков браузер вместо родного названия даёт английское
  const known = (l) => (own(l.code) === l.en && l.code !== 'en' ? '' : own(l.code))
  const rows = $derived.by(() => {
    const locale = getLocale()
    const q = plain(query.trim())
    return languages
      .map((l) => ({ ...l, name: l[locale], own: known(l), added: settings.languages.includes(l.code) }))
      .filter((l) => [l.ru, l.en, l.own, l.code].some((s) => plain(s).includes(q)))
      .sort((a, b) => b.added - a.added || a.name.localeCompare(b.name, locale))
  })
  const megabytes = (bytes) => t('{n} МБ', { n: Math.round(bytes / 1e6) })
</script>

<dialog bind:this={dialog} onclose={() => (open = false)} onclick={(e) => e.target === dialog && dialog.close()} aria-labelledby="languages-title">
  <div class="sheet">
    <header>
      <h2 id="languages-title">{t('Языки речи')}</h2>
      <button class="icon" title={t('Закрыть')} aria-label={t('Закрыть')} onclick={() => dialog.close()}><Icon name="close" /></button>
    </header>
    <p class="quiet">{t('Язык скачивается один раз, дальше он работает без интернета.')}</p>
    <label class="search">
      <Icon name="search" size={16} />
      <!-- svelte-ignore a11y_autofocus -->
      <input type="search" autofocus placeholder={t('Найти язык')} aria-label={t('Найти язык')} bind:value={query} />
    </label>
    {#if error}<p class="problem" role="alert">{error}</p>{/if}
    <ul>
      {#each rows as l (l.code)}
        {@render row(l)}
      {:else}
        <li class="quiet none">{t('Такого языка нет.')}</li>
      {/each}
    </ul>
  </div>
</dialog>

{#snippet label(l)}
  <span class="name">{l.name}{#if l.own && plain(l.own) !== plain(l.name)}<span class="quiet own">{l.own}</span>{/if}</span>
  {#if l.rough}<span class="quiet rough">{t('ошибается чаще')}</span>{/if}
{/snippet}

{#snippet row(l)}
  <li>
    {#if job?.code === l.code}
      <div class="line">
        {@render label(l)}
        <progress max={job.total || 1} value={job.done} aria-label={t('Скачивается: {name}', { name: l.name })}></progress>
        <button class="icon" title={t('Отменить')} aria-label={t('Отменить')} onclick={api.cancelLanguage}><Icon name="close" /></button>
      </div>
    {:else if l.added}
      <div class="line">
        {@render label(l)}
        <span class="ok"><Icon name="check" size={16} /></span>
        <button class="icon danger" disabled={settings.languages.length < 2} title={t('Убрать из списка')} aria-label={t('Убрать из списка: {name}', { name: l.name })} onclick={() => api.removeLanguage(l.code)}><Icon name="trash" /></button>
      </div>
    {:else}
      <button class="line add" disabled={!!job} onclick={() => onadd(l.code)}>
        {@render label(l)}
        <span class="quiet size">{l.ready ? t('Добавить') : megabytes(l.bytes)}</span>
        <span class="mark"><Icon name={l.ready ? 'plus' : 'download'} /></span>
      </button>
    {/if}
  </li>
{/snippet}

<style>
  dialog { width: min(520px, calc(100vw - 48px)); height: min(560px, calc(100vh - 48px)); padding: 0; border: 1px solid var(--line); border-radius: 14px; background: var(--ground); color: var(--ink); overflow: hidden; }
  dialog::backdrop { background: rgba(10, 14, 26, 0.4); }
  .sheet { display: flex; flex-direction: column; height: 100%; padding: 16px 16px 0; }
  header { display: flex; align-items: center; justify-content: space-between; }
  h2 { margin: 0; font-size: 17px; }
  .search { position: relative; display: block; margin: 12px 0; color: var(--quiet); }
  .search :global(svg) { position: absolute; left: 10px; top: 50%; transform: translateY(-50%); }
  .search input { width: 100%; padding: 7px 10px 7px 32px; color: var(--ink); }
  .problem { margin-bottom: 10px; color: var(--accent); }
  ul { flex: 1; overflow-y: auto; margin: 0 -16px; padding: 0 16px 16px; list-style: none; }
  li + li { border-top: 1px solid var(--line); }
  .line { display: flex; align-items: center; gap: 10px; width: 100%; min-height: 42px; padding: 5px 6px 5px 10px; border: 0; border-radius: 0; background: none; text-align: left; }
  .add:hover:not(:disabled) { background: var(--hover); }
  .add:hover:not(:disabled) .mark { color: var(--accent); }
  .name { flex: 1; min-width: 0; }
  .own::before { content: '·'; margin: 0 6px; }
  .rough, .size { font-size: 12px; white-space: nowrap; }
  .mark { display: grid; place-items: center; width: 30px; color: var(--quiet); }
  .ok { color: var(--good); }
  progress { width: 120px; height: 6px; accent-color: var(--accent); }
  .none { padding: 16px 10px; }
</style>
