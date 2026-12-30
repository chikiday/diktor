<script>
  import { t } from './i18n.svelte.js'
  import { untrack } from 'svelte'
  import Icon from './Icon.svelte'

  let { settings, change } = $props()

  const toRow = (t) => ({ text: t.text, heard: t.heard.join(', ') })
  let rows = $state(untrack(() => settings.dictionary.map(toRow)))
  let problem = $state('')

  async function save() {
    const dictionary = rows
      .map((r) => ({ text: r.text.trim(), heard: r.heard.split(',').map((h) => h.trim()).filter(Boolean) }))
      .filter((r) => r.text)
    problem = (await change({ dictionary })) ?? ''
  }
  function add() {
    rows.push({ text: '', heard: '' })
    requestAnimationFrame(() => document.querySelector('li:last-child input')?.focus())
  }
  /** Enter в последней строке начинает следующую. */
  function enter(e, i) {
    if (e.key === 'Enter' && i === rows.length - 1 && rows[i].text.trim()) add()
  }
  function remove(i) {
    rows.splice(i, 1)
    save()
  }
</script>

<h1>{t('Словарь')}</h1>
<p class="quiet intro">
  {t('Термины, имена и названия, в которых модель ошибается. Она будет охотнее их узнавать, а услышанные варианты приложение заменит на правильное написание. Подсказками модели служат первые 64 слова, замены работают для всех.')}
</p>

{#if rows.length}
  <div class="head quiet"><span>{t('Как писать')}</span><span>{t('Как слышится, через запятую')}</span></div>
  <ul class="group">
    {#each rows as row, i (row)}
      <li>
        <input type="text" aria-label={t('Как писать')} placeholder="Sentry" spellcheck="false" bind:value={row.text} onchange={save} onkeydown={(e) => enter(e, i)} />
        <input type="text" aria-label={t('Как слышится')} placeholder={t('сентри, в центре')} spellcheck="false" bind:value={row.heard} onchange={save} onkeydown={(e) => enter(e, i)} />
        <button class="icon danger" title={t('Удалить')} aria-label={t('Удалить {name}', { name: row.text })} onclick={() => remove(i)}><Icon name="trash" /></button>
      </li>
    {/each}
  </ul>
{/if}
{#if problem}<p role="alert">{problem}</p>{/if}
<button class="plain with-icon add" onclick={add}><Icon name="plus" size={16} />{t('Добавить слово')}</button>

<style>
  .intro { max-width: 60ch; margin-bottom: 18px; }
  .head, li { display: grid; grid-template-columns: 1fr 1.6fr 30px; gap: 10px; }
  .head { padding: 0 14px 6px; }
  ul { margin: 0; padding: 0; list-style: none; }
  li { padding: 9px 8px 9px 14px; align-items: center; }
  .add { margin-top: 12px; }
</style>
