import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { appState, uiState } from '../../state'
import type { Input } from '../../ui'

export interface NavItem {
  label: string
  to: string
  names: string[]
}

export const NAV_ITEMS: NavItem[] = [
  { label: 'Discover', to: '/', names: ['discover', 'movie', 'tv'] },
  { label: 'Movies', to: '/movies', names: ['movies'] },
  { label: 'Series', to: '/series', names: ['series'] },
  { label: 'Anime', to: '/anime', names: ['anime'] },
  { label: 'Library', to: '/library', names: ['library'] },
]

/** Controller composable managing Topbar navigation state, debounced search, and theme toggle. */
export function useTopbar() {
  const route = useRoute()
  const router = useRouter()

  const searchText = ref('')
  const searchInputRef = ref<InstanceType<typeof Input> | null>(null)
  const searchWrapRef = ref<HTMLElement | null>(null)
  let debounceTimer: number | null = null

  const searchOpen = computed(() => uiState.search.open)
  const isDark = computed(() => appState.theme.mode === 'dark')

  function isNavActive(item: NavItem): boolean {
    return item.names.includes(String(route.name ?? ''))
  }

  function clearDebounce(): void {
    if (debounceTimer !== null) {
      window.clearTimeout(debounceTimer)
      debounceTimer = null
    }
  }

  async function openSearch(): Promise<void> {
    uiState.menu.close()
    uiState.search.show()
    await nextTick()
    searchInputRef.value?.focus()
  }

  function closeSearchIfEmpty(): void {
    clearDebounce()
    if (!searchText.value.trim()) {
      uiState.search.close()
    }
  }

  function resetSearch(): void {
    clearDebounce()
    searchText.value = ''
    uiState.search.close()
    if (route.name === 'search') {
      void router.push({ name: 'discover' })
    }
  }

  function submitSearch(): void {
    clearDebounce()
    const trimmed = searchText.value.trim()
    if (trimmed) {
      void router.push({ name: 'search', query: { q: trimmed } })
    }
  }

  function toggleTheme(): void {
    appState.theme.toggle()
  }

  function onDocumentPointerDown(event: PointerEvent): void {
    if (!uiState.search.open) return
    const target = event.target as Node | null
    if (searchWrapRef.value && target && !searchWrapRef.value.contains(target)) {
      closeSearchIfEmpty()
    }
  }

  watch(
    () => uiState.search.open,
    (isOpen) => {
      if (!isOpen) clearDebounce()
    },
  )

  watch(searchText, (next) => {
    clearDebounce()
    const trimmed = next.trim()
    if (!trimmed) {
      if (route.name === 'search') {
        void router.replace({ name: 'search', query: {} })
      }
      return
    }
    debounceTimer = window.setTimeout(() => {
      const method = route.name === 'search' ? router.replace : router.push
      void method({ name: 'search', query: { q: trimmed } })
    }, 300)
  })

  watch(
    () => [route.name, route.query.q] as const,
    ([name, q]) => {
      if (name === 'search') {
        const value = typeof q === 'string' ? q : ''
        if (value !== searchText.value) {
          searchText.value = value
        }
        if (value) {
          uiState.search.show()
        }
      }
    },
    { immediate: true },
  )

  onMounted(() => {
    document.addEventListener('pointerdown', onDocumentPointerDown)
  })

  onUnmounted(() => {
    clearDebounce()
    document.removeEventListener('pointerdown', onDocumentPointerDown)
  })

  return {
    navItems: NAV_ITEMS,
    searchOpen,
    searchText,
    searchInputRef,
    searchWrapRef,
    isDark,
    isNavActive,
    openSearch,
    resetSearch,
    submitSearch,
    toggleTheme,
  }
}
