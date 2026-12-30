// Собирает лицензии всего, что попадает внутрь приложения, в src-tauri/resources/licenses.txt.
// Запускать после изменения зависимостей: `pnpm licenses`.
import { execFileSync } from 'node:child_process'
import { readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'

const root = join(import.meta.dirname, '..')
const TARGET = 'aarch64-apple-darwin'
const cargo = (...args) => execFileSync('cargo', args, { cwd: root, maxBuffer: 1e9, stdio: ['ignore', 'pipe', 'ignore'] }).toString()

// только то, что линкуется в приложение, без инструментов сборки
const linked = new Set(
  cargo('tree', '-p', 'diktor', '--target', TARGET, '-e', 'normal', '--prefix', 'none', '--format', '{p}')
    .split('\n').map((line) => line.match(/^(\S+) v(\S+)/)).filter(Boolean).map((m) => `${m[1]} ${m[2]}`),
)
const packages = JSON.parse(cargo('metadata', '--format-version', '1', '--locked', '--filter-platform', TARGET)).packages
  .filter((p) => p.source && linked.has(`${p.name} ${p.version}`))
  .map((p) => ({ name: p.name, version: p.version, license: p.license, url: p.repository, authors: p.authors, dir: dirname(p.manifest_path) }))
for (const name of ['svelte', '@tauri-apps/api']) {
  const dir = join(root, 'node_modules', name)
  const p = JSON.parse(readFileSync(join(dir, 'package.json')))
  packages.push({ name, version: p.version, license: p.license, url: p.repository.url.replace(/^git\+|\.git$/g, ''), authors: [], dir })
}
packages.sort((a, b) => (a.name < b.name ? -1 : 1))

const texts = new Map()
const without = []
for (const p of packages) {
  const files = readdirSync(p.dir).filter((f) => /^(licen[sc]e|copying|notice|unlicense|copyright)/i.test(f) && !/\.(rs|html)$/.test(f))
  let found = false
  for (const f of files) {
    let text
    try { text = readFileSync(join(p.dir, f), 'utf8').replaceAll('\r\n', '\n').trim() } catch { continue }
    if (!text) continue
    found = true
    const key = text.replace(/\s+/g, ' ')
    if (!texts.has(key)) texts.set(key, { text, users: [] })
    const users = texts.get(key).users
    if (!users.includes(p.name)) users.push(p.name)
  }
  if (!found) without.push(p)
}

const line = '='.repeat(80)
const own = readFileSync(join(root, 'THIRD_PARTY_LICENSES.md'), 'utf8').trim()
const apache = readFileSync(join(root, 'vendor/tinyasr/LICENSE'), 'utf8').trim()
const out = [
  'Diktor includes the components listed below. Each keeps its own license.',
  packages.map((p) => `${p.name} ${p.version}: ${p.license}${p.url ? `, ${p.url}` : ''}`).join('\n'),
  `${line}\n${own}`,
  `${line}\ntinyasr\n\n${apache}`,
  `${line}\nThese packages ship no license file. Their license is stated in their manifest:\n\n` +
    without.map((p) => `${p.name} ${p.version}: ${p.license}. ${p.authors.map((a) => a.replace(/ *<.*>/, '')).join(', ')}`.trim()).join('\n'),
  ...[...texts.values()].map(({ text, users }) => `${line}\n${users.join(', ')}\n\n${text}`),
].join('\n\n')
writeFileSync(join(root, 'src-tauri/resources/licenses.txt'), out + '\n')
console.log(`${packages.length} компонентов, ${texts.size} текстов, без файла лицензии ${without.length}, ${Math.round(out.length / 1024)} КБ`)
