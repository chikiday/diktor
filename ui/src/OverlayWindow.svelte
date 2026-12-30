<script>
  import { listen } from '@tauri-apps/api/event'
  import { setLocale } from './i18n.svelte.js'
  import Overlay from './Overlay.svelte'
  import { Scope } from './scope.js'

  const scope = new Scope()
  let view = $state({ phase: 'hidden', style: 'flat', position: 'bottom', language: 'en', message: '' })
  let text = $state('')
  let away = $state(null)
  let seconds = $state(0)
  let begun = 0

  listen('overlay:show', ({ payload }) => {
    scope.reset()
    text = ''
    away = null
    seconds = 0
    begun = Date.now()
    setLocale(payload.uiLanguage)
    view = payload
  })
  listen('overlay:phase', ({ payload }) => (view.phase = payload))
  listen('overlay:text', ({ payload }) => (text = payload))
  listen('overlay:away', ({ payload }) => (away = payload))
  listen('overlay:scope', ({ payload }) => scope.push(payload))

  setInterval(() => {
    if (view.phase === 'recording') seconds = (Date.now() - begun) / 1000
  }, 250)
</script>

<main class={[view.position, { edge: view.style === 'edge' }]}>
  {#key view.style}
    <Overlay look={view.style} phase={view.phase} position={view.position} language={view.language} message={view.message} {text} {away} {seconds} {scope} />
  {/key}
</main>

<style>
  :global(html, body) { margin: 0; background: transparent; overflow: hidden; }
  main {
    box-sizing: border-box;
    display: flex;
    justify-content: center;
    align-items: flex-end;
    width: 100vw;
    height: 100vh;
    padding: 12px 20px;
  }
  main.top { align-items: flex-start; }
  main.edge { padding: 0; }
</style>
