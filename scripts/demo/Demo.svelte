<script>
  // Ролик покадровый: render.mjs вызывает seek(время), страница рисует этот момент.
  import { flushSync } from 'svelte'
  import icon from '../../src-tauri/icons/128x128@2x.png'
  import Overlay from '../../ui/src/Overlay.svelte'
  import { Scope } from '../../ui/src/scope.js'

  let { scenes } = $props()

  const scope = new Scope()
  let now = $state(0)
  let pushed = 0

  const index = $derived(Math.max(0, scenes.findLastIndex((s) => now >= s.from)))
  const scene = $derived(scenes[index])
  const at = $derived(now - scene.from)
  const recording = $derived(!scene.end && at >= scene.start && at < scene.stop)
  const visible = $derived(recording ? 'recording' : at >= scene.stop && at < scene.stop + 0.15 ? 'finishing' : 'hidden')
  const heard = $derived(scene.end ? '' : at >= scene.stop + 0.1 ? scene.final : (scene.text.findLast(([t]) => at >= scene.voice + t)?.[1] ?? ''))
  // клавишу нажимают коротко в начале и в конце или держат всё время
  const down = $derived(scene.hold ? recording : [scene.start, scene.stop].some((t) => at >= t - 0.08 && at < t + 0.14))
  const caption = $derived(scene.end ? '' : scene.captions.findLast(([t]) => at >= t)[1])
  const fade = $derived(Math.min(1, at / 0.3, index === scenes.length - 1 ? 1 : (scene.length - at) / 0.3))
  const blink = $derived(recording || now % 1 < 0.55)

  window.seek = async (time) => {
    flushSync(() => (now = time))
    if (scene.end) return
    if (at < scene.start) {
      scope.reset()
      pushed = 0
    }
    // кадр осциллограммы приходит каждые 32 мс, как в приложении
    const due = Math.floor((at - scene.voice) / 0.032)
    for (; recording && pushed < due; pushed++) scope.push(scene.wave[pushed] ?? new Array(64).fill(0))
    await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)))
  }
</script>

<div class="stage">
  {#if scene.end}
    <div class="card" style:opacity={fade}>
      <img src={icon} alt="" />
      <h1>Diktor</h1>
      <p>Dictation that runs on your Mac. Your voice stays there.</p>
      <code>curl -fsSL https://raw.githubusercontent.com/chikiday/diktor/main/install.sh | sh</code>
    </div>
  {:else}
    <div class="scene" style:opacity={fade}>
      <div class="window">
        <header><i></i><i></i><i></i><span>{scene.title}</span></header>
        {#if scene.chat}
          <div class="chat">
            {#each scene.chat as line}<p class="bubble">{line}</p>{/each}
            <p class="field">{heard}<b class:off={!blink}></b></p>
          </div>
        {:else}
          <div class="page">
            {#each scene.lines as line}<p>{line}</p>{/each}
            <p>{heard}<b class:off={!blink}></b></p>
          </div>
        {/if}
      </div>
      <div class="overlay-place">
        {#key index}
          <Overlay look={scene.look} phase={visible} text={heard} seconds={Math.max(0, at - scene.start)} language={scene.language} {scope} />
        {/key}
      </div>
      <footer><kbd class:down>right ⌥</kbd><span>{caption}</span></footer>
    </div>
  {/if}
</div>

<style>
  :global(html, body) { margin: 0; overflow: hidden; }
  .stage { position: relative; width: 960px; height: 600px; background: linear-gradient(160deg, #b9c7d9, #d9cbbb); font: 17px/1.5 -apple-system, sans-serif; color: #1f2433; }
  .scene, .card { position: absolute; inset: 0; }
  .window { position: absolute; left: 120px; top: 36px; width: 720px; height: 336px; border-radius: 12px; background: #fffefb; box-shadow: 0 0 0 0.5px rgba(20, 25, 40, 0.25), 0 18px 50px rgba(20, 25, 40, 0.25); overflow: hidden; }
  header { display: flex; align-items: center; gap: 8px; height: 40px; padding: 0 14px; background: #efece5; border-bottom: 1px solid #dcd8cf; }
  header i { width: 12px; height: 12px; border-radius: 50%; background: #cfcabf; }
  header span { flex: 1; margin-right: 60px; text-align: center; font-size: 14px; font-weight: 600; color: #5c5f6b; }
  .page { padding: 22px 32px; font-size: 21px; }
  .page p { margin: 0 0 12px; }
  .page p:first-child { font-size: 26px; font-weight: 700; }
  .chat { box-sizing: border-box; display: flex; flex-direction: column; height: 296px; padding: 22px 24px; }
  .bubble { align-self: flex-start; margin: 0 0 10px; padding: 9px 15px; border-radius: 16px; background: #ece8df; font-size: 19px; }
  .field { margin: auto 0 0; min-height: 30px; padding: 11px 16px; border: 1px solid #cfcabf; border-radius: 12px; font-size: 20px; }
  b { display: inline-block; width: 2px; height: 1.15em; margin-left: 1px; vertical-align: -0.2em; background: #b5451f; }
  b.off { opacity: 0; }
  .overlay-place { position: absolute; left: 170px; right: 170px; bottom: 98px; display: flex; justify-content: center; }
  footer { position: absolute; left: 0; right: 0; bottom: 28px; display: flex; justify-content: center; align-items: center; gap: 16px; font-size: 21px; font-weight: 600; }
  kbd { padding: 6px 14px; border-radius: 8px; background: #fffefb; box-shadow: 0 3px 0 #a9a497, 0 0 0 1px #c9c4b7; font: inherit; font-size: 18px; }
  kbd.down { transform: translateY(3px); background: #c04f27; color: #fff; box-shadow: 0 0 0 1px #8f3715; }
  .card { display: flex; flex-direction: column; align-items: center; justify-content: center; }
  .card img { width: 120px; height: 120px; }
  h1 { margin: 10px 0 4px; font-size: 44px; }
  .card p { margin: 0 0 28px; font-size: 22px; }
  code { padding: 13px 20px; border-radius: 10px; background: #1f2a44; color: #f6efe4; font: 15.5px ui-monospace, Menlo, monospace; }
</style>
