export type ThemeMode = 'light' | 'dark'

const STORAGE_KEY = 'hubarr.theme'

function resolveInitialTheme(): ThemeMode {
  if (typeof localStorage !== 'undefined') {
    const saved = localStorage.getItem(STORAGE_KEY)
    if (saved === 'light' || saved === 'dark') return saved
  }
  if (typeof window !== 'undefined' && window.matchMedia('(prefers-color-scheme: light)').matches) {
    return 'light'
  }
  return 'dark'
}

export class ThemeState {
  mode: ThemeMode = resolveInitialTheme()

  apply(): void {
    if (typeof document === 'undefined') return
    const root = document.documentElement
    root.classList.toggle('dark', this.mode === 'dark')
    root.classList.toggle('light', this.mode === 'light')
  }

  setMode(mode: ThemeMode): void {
    this.mode = mode
    if (typeof localStorage !== 'undefined') {
      localStorage.setItem(STORAGE_KEY, mode)
    }
    this.apply()
  }

  toggle(): void {
    this.setMode(this.mode === 'dark' ? 'light' : 'dark')
  }
}
