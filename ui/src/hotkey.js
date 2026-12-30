import { t } from './i18n.svelte.js'

const MODIFIER = /^(Alt|Control|Meta|Shift)(Left|Right)$/

const NAMES = {
  AltRight: 'Правый ⌥', AltLeft: 'Левый ⌥', MetaRight: 'Правый ⌘', MetaLeft: 'Левый ⌘',
  ControlRight: 'Правый ⌃', ControlLeft: 'Левый ⌃', ShiftRight: 'Правый ⇧', ShiftLeft: 'Левый ⇧',
  Ctrl: '⌃', Alt: '⌥', Shift: '⇧', Super: '⌘',
  Space: 'Пробел', Enter: '↩', Backspace: '⌫', Tab: '⇥', ArrowUp: '↑', ArrowDown: '↓', ArrowLeft: '←', ArrowRight: '→',
  Minus: '-', Equal: '=', BracketLeft: '[', BracketRight: ']', Semicolon: ';', Quote: "'", Backquote: '`',
  Backslash: '\\', Comma: ',', Period: '.', Slash: '/',
}

/** Клавиши для показа: «Ctrl+Shift+KeyD» → ['⌃', '⇧', 'D'] */
export function keyLabels(hotkey) {
  return hotkey.split('+').map((k) => NAMES[k] ? t(NAMES[k]) : k.replace(/^(Key|Digit)/, ''))
}

/**
 * Собирает новую клавишу из событий клавиатуры. Возвращает { hotkey } когда готово,
 * { error } когда так нельзя, иначе undefined.
 */
export function createCapture() {
  let lone = null
  return {
    down(e) {
      if (MODIFIER.test(e.code)) {
        lone = e.metaKey + e.ctrlKey + e.altKey + e.shiftKey > 1 ? null : e.code
        return
      }
      lone = null
      const functional = /^F\d+$/.test(e.code)
      if (!functional && !(e.metaKey || e.ctrlKey || e.altKey)) {
        return { error: t('Добавьте ⌃, ⌥ или ⌘: одиночная клавиша перестала бы печатать.') }
      }
      const parts = [e.ctrlKey && 'Ctrl', e.altKey && 'Alt', e.shiftKey && 'Shift', e.metaKey && 'Super', e.code]
      return { hotkey: parts.filter(Boolean).join('+') }
    },
    up(e) {
      if (lone === e.code) return { hotkey: lone }
    },
  }
}
