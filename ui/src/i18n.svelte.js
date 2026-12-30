import en from './en.js'

let locale = $state('en')

export function setLocale(next) {
  locale = next
  document.documentElement.lang = next
}
export const getLocale = () => locale

/** Перевод русской строки. `{имя}` в строке заменяется значением из `values`. */
export function t(text, values = {}) {
  const found = locale === 'en' ? (en[text] ?? text) : text
  return found.replace(/\{(\w+)\}/g, (whole, name) => values[name] ?? whole)
}
