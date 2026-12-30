// Собирает docs/demo.mp4 и docs/demo.gif: `pnpm demo`. Нужны macOS, ffmpeg и Google Chrome.
//
// Окна в ролике нарисованы, но плашка настоящая, а текст и его задержки выдало само распознавание
// на озвученных фразах. Французская модель берётся из папки DIKTOR_MODELS.
import { execFileSync, spawn } from 'node:child_process'
import { mkdtempSync, readFileSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { svelte } from '@sveltejs/vite-plugin-svelte'
import { createServer } from 'vite'

const FPS = 30
const root = join(import.meta.dirname, '../..')
const tmp = mkdtempSync(join(tmpdir(), 'diktor-demo-'))
const run = (cmd, args) => execFileSync(cmd, args, { cwd: root, stdio: ['ignore', 'pipe', 'inherit'], maxBuffer: 1e8 }).toString()

const SCRIPT = [
  {
    voice: ['Samantha', "Let's move the call to Thursday. I need one more day for the report."],
    language: 'en', look: 'wide', title: 'Notes', lines: ['Team update'],
    captions: [[0, 'Press the key and speak'], ['stop', 'Press again to finish']], rest: 1.5,
  },
  {
    voice: ['Samantha', 'Can you check the error in Sentry before the release?'],
    language: 'en', look: 'compact', title: 'Chat', hold: true, terms: ['Sentry=century'],
    chat: ['The build is ready.', 'Anything else before we ship?'],
    captions: [[0, 'Or hold it while you talk'], ['stop', 'Your dictionary turned “century” into “Sentry”']], rest: 2.4,
  },
  {
    voice: ['Thomas', 'On se retrouve demain à huit heures, devant la gare.'],
    language: 'fr', look: 'flat', title: 'Messages', chat: ['Tu arrives quand ?'],
    captions: [[0, '81 languages, downloaded when you need them']], rest: 1.5,
  },
]

function scene(s, i, from) {
  const wav = join(tmp, `${i}.wav`)
  run('say', ['-v', s.voice[0], '-r', '175', '-o', wav, '--data-format=LEI16@16000', s.voice[1]])
  const out = run('cargo', ['run', '-q', '--release', '-p', 'stt-core', '--example', 'probe', '--', wav, s.language, ...(s.terms ?? [])])
  const text = [...out.matchAll(/^ *([\d.]+)s {2}(.*)$/gm)].map((m) => [+m[1], m[2]])
  const final = out.match(/^ИТОГ: (.*)$/m)[1]
  console.log(`${i + 1}. ${final}`)

  const bytes = readFileSync(wav)
  const start = bytes.indexOf('data') + 8
  const pcm = Array.from({ length: (bytes.length - start) >> 1 }, (_, k) => bytes.readInt16LE(start + k * 2) / 32768)
  // то же, что points() в src-tauri/src/overlay.rs
  const wave = Array.from({ length: Math.floor(pcm.length / 512) }, (_, f) =>
    Array.from({ length: 64 }, (_, p) => pcm.slice(f * 512 + p * 8, f * 512 + p * 8 + 8).reduce((m, x) => (Math.abs(x) > Math.abs(m) ? x : m), 0)),
  )
  const begin = 1.1
  const voice = begin + 0.25
  const stop = voice + pcm.length / 16000 + 0.15
  const captions = s.captions.map(([t, c]) => [t === 'stop' ? stop : t, c])
  return { ...s, from, start: begin, voice, stop, length: stop + s.rest, captions, text, final, wave, wav }
}

const scenes = []
let total = 0
for (const [i, s] of SCRIPT.entries()) {
  scenes.push(scene(s, i, total))
  total += scenes.at(-1).length
}
scenes.push({ end: true, from: total, length: 3 })
total += 3

const server = await createServer({
  configFile: false, root: import.meta.dirname, logLevel: 'error', cacheDir: join(tmp, 'vite'),
  server: { port: 5198, strictPort: true, fs: { allow: [root] } },
  plugins: [svelte(), { name: 'demo', configureServer: (s) => void s.middlewares.use('/@demo', (_, res) => res.end(JSON.stringify({ scenes }))) }],
})
await server.listen()
const chrome = spawn('/Applications/Google Chrome.app/Contents/MacOS/Google Chrome', [
  '--headless=new', '--remote-debugging-port=9333', `--user-data-dir=${join(tmp, 'chrome')}`, '--no-first-run', '--hide-scrollbars', 'about:blank',
], { stdio: 'ignore' })

try {
  const page = await retry(async () => (await (await fetch('http://127.0.0.1:9333/json')).json()).find((p) => p.type === 'page'))
  const socket = new WebSocket(page.webSocketDebuggerUrl)
  await new Promise((ok) => (socket.onopen = ok))
  const waiting = new Map()
  socket.onmessage = ({ data }) => {
    const { id, result, error } = JSON.parse(data)
    if (id) waiting.get(id)(error ? Promise.reject(new Error(error.message)) : result)
  }
  let id = 0
  const send = (method, params = {}) => new Promise((ok) => (waiting.set(++id, ok), socket.send(JSON.stringify({ id, method, params }))))
  const js = (expression) => send('Runtime.evaluate', { expression, awaitPromise: true }).then((r) => {
    if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text)
    return r.result.value
  })
  await send('Emulation.setDeviceMetricsOverride', { width: 960, height: 600, deviceScaleFactor: 1.5, mobile: false })
  await send('Page.navigate', { url: 'http://localhost:5198/' })
  await retry(async () => (await js('typeof window.seek')) === 'function')
  await js('document.fonts.ready.then(() => 1)')

  const mp4 = join(root, 'docs/demo.mp4')
  const audio = scenes.filter((s) => s.wav)
  const delayed = audio.map((s, i) => `[${i + 1}]adelay=${Math.round((s.from + s.voice) * 1000)}[a${i}]`).join(';')
  const ffmpeg = spawn('ffmpeg', [
    '-v', 'error', '-y', '-f', 'image2pipe', '-framerate', String(FPS), '-c:v', 'mjpeg', '-i', '-', ...audio.flatMap((s) => ['-i', s.wav]),
    '-filter_complex', `${delayed};${audio.map((_, i) => `[a${i}]`).join('')}amix=inputs=${audio.length}:normalize=0,apad[a]`,
    '-map', '0:v', '-map', '[a]', '-shortest', '-c:v', 'libx264', '-crf', '20', '-pix_fmt', 'yuv420p', '-c:a', 'aac', '-movflags', '+faststart', mp4,
  ], { stdio: ['pipe', 'inherit', 'inherit'] })
  const done = new Promise((ok, no) => ffmpeg.on('close', (code) => (code ? no(new Error(`ffmpeg: ${code}`)) : ok())))
  for (let f = 0; f < total * FPS; f++) {
    await js(`window.seek(${f / FPS})`)
    const { data } = await send('Page.captureScreenshot', { format: 'jpeg', quality: 95 })
    if (!ffmpeg.stdin.write(Buffer.from(data, 'base64'))) await new Promise((ok) => ffmpeg.stdin.once('drain', ok))
  }
  ffmpeg.stdin.end()
  await done
  run('ffmpeg', ['-v', 'error', '-y', '-i', mp4, '-vf', 'fps=15,scale=800:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=128:stats_mode=diff[p];[b][p]paletteuse=dither=none:diff_mode=rectangle', join(root, 'docs/demo.gif')])
  console.log(`готово: ${total.toFixed(1)} с`)
} finally {
  chrome.kill()
  await server.close()
  rmSync(tmp, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 })
}

async function retry(action) {
  for (let i = 0; i < 100; i++) {
    const value = await action().catch(() => null)
    if (value) return value
    await new Promise((ok) => setTimeout(ok, 100))
  }
  throw new Error('Chrome или страница не ответили')
}
