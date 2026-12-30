import assert from 'node:assert/strict'
import { readdirSync, readFileSync } from 'node:fs'
import test from 'node:test'
import en from './src/en.js'

const RUSSIAN = /[а-яё]/i
const dir = new URL('./src/', import.meta.url)
const sources = readdirSync(dir)
  .filter((f) => /\.(svelte|js)$/.test(f) && f !== 'en.js')
  .map((file) => {
    const code = readFileSync(new URL(file, dir), 'utf8')
      .replace(/\/\*[\s\S]*?\*\//g, '')
      .replace(/(^|\s)\/\/.*$/gm, '')
      // язык всегда подписан на нём самом
      .replace(/<option [^>]*lang="ru"[^>]*>[^<]*<\/option>/g, '')
    return { file, code }
  })

test('у каждой строки интерфейса есть английский перевод', () => {
  const missing = []
  for (const { file, code } of sources) {
    const rest = code.replace(/'([^'\n]*)'/g, (_, text) => {
      if (RUSSIAN.test(text) && !(text in en)) missing.push(`${file}: ${text}`)
      return ''
    })
    // русский текст вне кавычек не проходит через t()
    for (const line of rest.split('\n')) if (RUSSIAN.test(line)) missing.push(`${file}: без t(): ${line.trim()}`)
  }
  assert.deepEqual(missing, [])
})

test('в переводах нет лишнего, русского и потерянных подстановок', () => {
  const all = sources.map((s) => s.code).join('\n')
  const slots = (s) => (s.match(/\{\w+\}/g) ?? []).sort()
  for (const [ru, text] of Object.entries(en)) {
    assert.ok(all.includes(`'${ru}'`), `не используется: ${ru}`)
    assert.ok(!RUSSIAN.test(text), `не переведено: ${text}`)
    assert.deepEqual(slots(text), slots(ru), ru)
  }
})
