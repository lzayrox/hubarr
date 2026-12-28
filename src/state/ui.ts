import { reactive } from 'vue'

export type MenuState =
  | { kind: 'profile' }
  | { kind: 'player-episodes' }
  | { kind: 'player-tracks' }
  | { kind: 'player-speed' }
  | { kind: 'player-settings' }

type MenuKind = MenuState['kind']

class MenuController {
  active: MenuState | null = null

  is(kind: MenuKind): boolean {
    return this.active?.kind === kind
  }

  open(kind: MenuKind): void {
    this.active = { kind }
  }

  toggle(kind: MenuKind): void {
    if (this.is(kind)) {
      this.close()
      return
    }
    this.open(kind)
  }

  close(): void {
    this.active = null
  }
}

class SearchController {
  open = false

  show(): void {
    this.open = true
  }

  close(): void {
    this.open = false
  }

  toggle(): void {
    this.open = !this.open
  }
}

class UiState {
  menu = reactive(new MenuController())
  search = reactive(new SearchController())

  /** Closes the topmost active global UI surface (menu before search). */
  handleBack(): boolean {
    if (this.menu.active) {
      this.menu.close()
      return true
    }
    if (this.search.open) {
      this.search.close()
      return true
    }
    return false
  }
}

/** Unified reactive UI state controlling menus and shared overlays. */
export const uiState = reactive(new UiState())
