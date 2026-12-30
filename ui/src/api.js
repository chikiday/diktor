import { invoke } from '@tauri-apps/api/core'

export const api = {
  getSettings: () => invoke('get_settings'),
  setSettings: (settings) => invoke('set_settings', { settings }),
  languages: () => invoke('list_languages'),
  addLanguage: (code) => invoke('add_language', { code }),
  cancelLanguage: () => invoke('cancel_language'),
  removeLanguage: (code) => invoke('remove_language', { code }),
  pauseHotkey: (paused) => invoke('pause_hotkey', { paused }),
  microphones: () => invoke('list_microphones'),
  permissions: () => invoke('permissions'),
  requestPermission: (what) => invoke('request_permission', { what }),
  previewSound: (theme, cue, volume) => invoke('preview_sound', { theme, cue, volume }),
  history: () => invoke('list_history'),
  removeHistory: (id) => invoke('remove_history', { id }),
  restoreHistory: (entry) => invoke('restore_history', { entry }),
  clearHistory: () => invoke('clear_history'),
  copy: (value) => invoke('copy_text', { value }),
  getAutostart: () => invoke('get_autostart'),
  setAutostart: (enabled) => invoke('set_autostart', { enabled }),
}
