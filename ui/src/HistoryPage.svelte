<script>
  import { getLocale, t } from './i18n.svelte.js'
  import { listen } from '@tauri-apps/api/event'
  import { onMount } from 'svelte'
  import { api } from './api.js'
  import Icon from './Icon.svelte'
  import Row from './Row.svelte'
  import Switch from './Switch.svelte'

  let { settings, change } = $props()

  /** Длиннее этого запись свёрнута. */
  const LONG = 420
  const KEPT = { 0: 'Хранится всегда', 365: 'Хранится год', 30: 'Хранится 30 дней', 7: 'Хранится 7 дней', 1: 'Хранится сутки' }

  let entries = $state([])
  let loaded = $state(false)
  let query = $state('')
  let copied = $state(null)
  let removed = $state(null)
  let confirming = $state(false)
  let limit = $state(100)
  let opened = $state({})
  let search = $state()
  let undoTimer

  const found = $derived(entries.filter((e) => e.text.toLowerCase().includes(query.trim().toLowerCase())))
  const days = $derived(Object.entries(Object.groupBy(found.slice(0, limit), (e) => day(e.at))))
  const storage = $derived(t(settings.history ? (KEPT[settings.historyDays] ?? KEPT[0]) : 'Новые записи не сохраняются'))

  async function load() {
    entries = await api.history()
    loaded = true
  }
  onMount(() => {
    load()
    const off = listen('history:changed', load)
    return () => {
      clearTimeout(undoTimer)
      off.then((f) => f())
    }
  })

  function day(at) {
    const date = new Date(at)
    const today = new Date()
    const yesterday = new Date(today)
    yesterday.setDate(today.getDate() - 1)
    if (date.toDateString() === today.toDateString()) return t('Сегодня')
    if (date.toDateString() === yesterday.toDateString()) return t('Вчера')
    return date.toLocaleDateString(getLocale(), { day: 'numeric', month: 'long', year: date.getFullYear() === today.getFullYear() ? undefined : 'numeric' })
  }
  const time = (at) => new Date(at).toLocaleTimeString(getLocale(), { hour: '2-digit', minute: '2-digit', hour12: false })
  const length = (s) => (s < 60 ? t('{s} с', { s: Math.max(1, Math.round(s)) }) : t('{m} мин {s} с', { m: Math.floor(s / 60), s: Math.floor(s % 60) }))

  async function copy(entry) {
    await api.copy(entry.text)
    copied = entry.id
    setTimeout(() => copied === entry.id && (copied = null), 1500)
  }
  async function remove(entry) {
    await api.removeHistory(entry.id)
    await load()
    removed = $state.snapshot(entry)
    clearTimeout(undoTimer)
    undoTimer = setTimeout(() => (removed = null), 7000)
  }
  async function undo() {
    const entry = removed
    removed = null
    await api.restoreHistory(entry)
    load()
  }
  async function clear() {
    await api.clearHistory()
    confirming = false
    removed = null
    load()
  }
  function keys(e) {
    if ((e.metaKey || e.ctrlKey) && e.code === 'KeyF' && search) {
      e.preventDefault()
      search.select()
    }
  }
</script>

<svelte:window onkeydown={keys} />

<h1>{t('История')}</h1>

<details class="group storage">
  <summary>
    <span class="arrow"><Icon name="chevron" size={14} /></span>
    <span>{storage}</span>
    <span class="quiet">{t('только на этом компьютере, без звука')}</span>
  </summary>
  <Row title={t('Сохранять распознанный текст')} hint={t('Уже сохранённые записи останутся, даже если выключить.')}>
    <Switch label={t('Сохранять распознанный текст')} checked={settings.history} onchange={(history) => change({ history })} />
  </Row>
  <Row title={t('Срок хранения')} hint={t('Более старые записи удаляются без возврата.')}>
    <select aria-label={t('Срок хранения')} value={String(settings.historyDays)} onchange={(e) => change({ historyDays: +e.target.value })}>
      <option value="0">{t('Всегда')}</option>
      <option value="365">{t('Год')}</option>
      <option value="30">{t('30 дней')}</option>
      <option value="7">{t('7 дней')}</option>
      <option value="1">{t('Сутки')}</option>
    </select>
  </Row>
  <Row title={confirming ? t('Удалить все записи ({count}) без возврата?', { count: entries.length }) : t('Очистить историю')}>
    {#if confirming}
      <button class="plain primary" onclick={clear}>{t('Удалить всё')}</button>
      <button class="plain" onclick={() => (confirming = false)}>{t('Отмена')}</button>
    {:else}
      <button class="plain" disabled={!entries.length} onclick={() => (confirming = true)}>{t('Очистить…')}</button>
    {/if}
  </Row>
</details>

{#if entries.length}
  <label class="search">
    <Icon name="search" size={16} />
    <input type="search" placeholder={t('Найти в истории')} aria-label={t('Найти в истории')} bind:this={search} bind:value={query} />
  </label>
  {#each days as [name, list] (name)}
    <h2>{name}</h2>
    <ul class="group">
      {#each list as entry (entry.id)}
        <li>
          <div class="body">
            <p class={{ clamp: entry.text.length > LONG && !opened[entry.id] }}>{entry.text}</p>
            {#if entry.text.length > LONG}
              <button class="link more" onclick={() => (opened[entry.id] = !opened[entry.id])}>{opened[entry.id] ? t('Свернуть') : t('Показать полностью')}</button>
            {/if}
            <div class="meta quiet">{time(entry.at)}{entry.app ? ` · ${entry.app}` : ''} · {length(entry.seconds)}</div>
          </div>
          <div class="actions">
            <button class={['icon', { done: copied === entry.id }]} title={t('Скопировать')} aria-label={copied === entry.id ? t('Скопировано') : t('Скопировать')} onclick={() => copy(entry)}>
              <Icon name={copied === entry.id ? 'check' : 'copy'} />
            </button>
            <button class="icon danger" title={t('Удалить')} aria-label={t('Удалить')} onclick={() => remove(entry)}><Icon name="trash" /></button>
          </div>
        </li>
      {/each}
    </ul>
  {:else}
    <p class="quiet none">{t('Ничего не найдено по запросу «{query}».', { query: query.trim() })}</p>
  {/each}
  {#if found.length > limit}<button class="plain next" onclick={() => (limit += 200)}>{t('Показать ещё')}</button>{/if}
{:else if loaded}
  <p class="quiet none">{t('Здесь появится всё, что вы продиктуете. Если текст попал не туда, его можно будет скопировать отсюда.')}</p>
{/if}

{#if removed}
  <div class="toast" role="status">{t('Запись удалена')} <button onclick={undo}>{t('Вернуть')}</button></div>
{/if}

<style>
  .storage summary { display: flex; align-items: center; gap: 8px; padding: 10px 14px; border-radius: 10px; list-style: none; }
  .storage summary::-webkit-details-marker { display: none; }
  .storage summary:hover { background: var(--hover); }
  .storage[open] summary { border-radius: 10px 10px 0 0; }
  .arrow { color: var(--quiet); transition: transform 0.15s; }
  .storage[open] .arrow { transform: rotate(90deg); }

  .search { position: relative; display: block; margin-top: 16px; color: var(--quiet); }
  .search :global(svg) { position: absolute; left: 10px; top: 50%; transform: translateY(-50%); }
  .search input { width: 100%; padding: 7px 10px 7px 32px; color: var(--ink); }

  ul { margin: 0; padding: 0; list-style: none; overflow: hidden; }
  li { display: flex; gap: 12px; padding: 11px 8px 11px 14px; transition: background 0.12s; }
  li:hover, li:focus-within { background: var(--hover); }
  .body { flex: 1; min-width: 0; }
  li p { user-select: text; -webkit-user-select: text; cursor: text; white-space: pre-wrap; overflow-wrap: anywhere; }
  .clamp { display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 5; line-clamp: 5; overflow: hidden; }
  .more { margin-left: -4px; }
  .meta { margin-top: 3px; font-size: 12px; font-variant-numeric: tabular-nums; }
  /* бледные всегда, чтобы их можно было найти; яркие под курсором */
  .actions { flex: none; display: flex; gap: 2px; opacity: 0.45; transition: opacity 0.12s; }
  li:hover .actions, li:focus-within .actions { opacity: 1; }
  .done { color: var(--good); }

  .none { margin-top: 24px; max-width: 52ch; }
  .next { margin-top: 12px; }
  .toast {
    position: fixed; left: calc(50% + 89px); bottom: 20px; transform: translateX(-50%);
    display: flex; align-items: center; gap: 14px; padding: 9px 10px 9px 16px;
    border-radius: 10px; background: #1f2a44; color: #f6efe4; box-shadow: 0 6px 20px rgba(10, 14, 26, 0.3);
  }
  .toast button { padding: 4px 10px; border: 0; border-radius: 6px; background: rgba(255, 255, 255, 0.14); color: #ffd9a0; font-weight: 600; }
  .toast button:hover { background: rgba(255, 255, 255, 0.24); }
</style>
