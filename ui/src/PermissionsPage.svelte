<script>
  import { t } from './i18n.svelte.js'
  import { api } from './api.js'
  import Icon from './Icon.svelte'
  import { keyLabels } from './hotkey.js'
  import Row from './Row.svelte'

  let { settings, access } = $props()
  const ready = $derived(access.microphone === 'granted' && access.accessibility === 'granted')
</script>

<h1>{t('Разрешения')}</h1>

<div class="group">
  <Row title={t('Микрофон')} hint={t('Включается только на время записи. Речь распознаётся на этом компьютере.')}>
    {#if access.microphone === 'granted'}<span class="ok"><Icon name="check" size={16} />{t('Есть')}</span>
    {:else}<button class="plain primary" onclick={() => api.requestPermission('microphone')}>{access.microphone === 'unknown' ? t('Разрешить') : t('Открыть настройки')}</button>{/if}
  </Row>
  <Row title={t('Универсальный доступ')} hint={t('Нужен, чтобы печатать в поле ввода и замечать горячую клавишу в других приложениях.')}>
    {#if access.accessibility === 'granted'}<span class="ok"><Icon name="check" size={16} />{t('Есть')}</span>
    {:else}<button class="plain primary" onclick={() => api.requestPermission('accessibility')}>{t('Открыть настройки')}</button>{/if}
  </Row>
</div>

{#if ready}
  <div class="try">
    <p>{t('Всё готово. Поставьте курсор в поле, нажмите {key} и скажите что-нибудь.', { key: keyLabels(settings.hotkey).join(' ') })}</p>
    <textarea rows="4" aria-label={t('Проба диктовки')} placeholder={t('Текст появится здесь')}></textarea>
  </div>
{:else}
  <p class="quiet note">
    {t('В списке «Универсальный доступ» включите переключатель напротив Diktor. Если он уже включён, а здесь написано обратное, удалите Diktor из списка кнопкой «−» и добавьте снова: так бывает после пересборки приложения.')}
  </p>
{/if}

<style>
  .ok { display: flex; align-items: center; gap: 5px; color: var(--good); }
  .note { margin-top: 14px; max-width: 62ch; }
  .try { margin-top: 22px; display: grid; gap: 10px; }
  textarea { padding: 10px 12px; border: 1px solid var(--line); border-radius: 10px; background: var(--field); resize: vertical; }
</style>
