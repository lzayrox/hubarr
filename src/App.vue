<script setup lang="ts">
import { Moon, Search, Sun, X } from '@lucide/vue'
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { ProfileMenu } from './components'
import { appState } from './state'
import { Button, Input, ToastContainer } from './ui'

interface NavItem {
  label: string
  to: string
  names: string[]
}

const NAV_ITEMS: NavItem[] = [
  { label: 'Discover', to: '/', names: ['discover', 'movie', 'tv'] },
  { label: 'Movies', to: '/movies', names: ['movies'] },
  { label: 'Series', to: '/series', names: ['series'] },
  { label: 'Anime', to: '/anime', names: ['anime'] },
  { label: 'Library', to: '/library', names: ['library'] },
]

const route = useRoute()
const router = useRouter()

const searchOpen = ref(false)
const searchText = ref('')
const searchInputRef = ref<InstanceType<typeof Input> | null>(null)
const searchWrapRef = ref<HTMLElement | null>(null)

let debounceTimer: number | null = null

const showTopbar = computed(
  () => route.name !== 'watch' && route.name !== 'login' && route.name !== 'setup',
)

function isNavActive(item: NavItem): boolean {
  return item.names.includes(String(route.name ?? ''))
}

async function openSearch() {
  searchOpen.value = true
  await nextTick()
  searchInputRef.value?.focus()
}

function clearDebounce() {
  if (debounceTimer !== null) {
    window.clearTimeout(debounceTimer)
    debounceTimer = null
  }
}

function closeSearch() {
  clearDebounce()
  if (!searchText.value.trim()) {
    searchOpen.value = false
  }
}

function resetSearch() {
  clearDebounce()
  searchText.value = ''
  searchOpen.value = false
  if (route.name === 'search') {
    void router.push({ name: 'discover' })
  }
}

function onSearchKeyDown(event: KeyboardEvent) {
  if (event.key === 'Escape') {
    clearDebounce()
    searchOpen.value = false
  } else if (event.key === 'Enter') {
    clearDebounce()
    const trimmed = searchText.value.trim()
    if (trimmed) {
      void router.push({ name: 'search', query: { q: trimmed } })
    }
  }
}

function onDocumentPointerDown(event: PointerEvent) {
  if (!searchOpen.value) return
  const target = event.target as Node | null
  if (searchWrapRef.value && target && !searchWrapRef.value.contains(target)) {
    closeSearch()
  }
}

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
        searchOpen.value = true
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
</script>

<template>
  <div class="app-shell">
    <header v-if="showTopbar" class="topbar">
      <div class="left">
        <RouterLink to="/" class="brand">hubarr</RouterLink>
        <nav class="nav-links" aria-label="Primary">
          <RouterLink
            v-for="item in NAV_ITEMS"
            :key="item.to"
            :to="item.to"
            :class="['link', { active: isNavActive(item) }]"
          >
            {{ item.label }}
          </RouterLink>
        </nav>
      </div>

      <div class="right">
        <div ref="searchWrapRef" :class="['search-slot', { open: searchOpen }]">
          <Transition name="search-expand">
            <Input
              v-if="searchOpen"
              ref="searchInputRef"
              v-model="searchText"
              class="input"
              type="search"
              placeholder="Search movies, series..."
              aria-label="Search catalog"
              @keydown="onSearchKeyDown"
            >
              <template #leading>
                <Search :size="15" class="leading" />
              </template>
              <template #trailing>
                <button
                  type="button"
                  class="clear"
                  aria-label="Clear search"
                  @click="resetSearch"
                >
                  <X :size="14" />
                </button>
              </template>
            </Input>
          </Transition>

          <Button
            v-if="!searchOpen"
            variant="icon"
            class="topbar-icon-btn"
            aria-label="Search"
            title="Search"
            @click="openSearch"
          >
            <Search :size="18" />
          </Button>
        </div>

        <Button
          variant="icon"
          class="topbar-icon-btn"
          :aria-label="appState.theme.mode === 'dark' ? 'Switch to light mode' : 'Switch to dark mode'"
          :title="appState.theme.mode === 'dark' ? 'Light mode' : 'Dark mode'"
          @click="appState.theme.toggle()"
        >
          <Sun v-if="appState.theme.mode === 'dark'" :size="18" />
          <Moon v-else :size="18" />
        </Button>

        <ProfileMenu />
      </div>
    </header>

    <main :class="{ 'page-offset': showTopbar }">
      <RouterView />
    </main>

    <ToastContainer />
  </div>
</template>

<style scoped>
.app-shell {
  min-height: 100vh;
  background-color: var(--bg-app);
  color: var(--text-primary);

  .topbar {
    position: fixed;
    top: 0;
    left: 0;
    right: 0;
    z-index: 40;
    height: 56px;
    padding: 0 1.5rem;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    background-color: var(--bg-sidebar);
    border-bottom: 1px solid var(--border-subtle);
    color: var(--text-primary);

    .left {
      display: flex;
      align-items: center;
      gap: 1.75rem;
      min-width: 0;
    }

    .brand {
      font-size: 1.125rem;
      font-weight: 700;
      letter-spacing: -0.02em;
      color: inherit;
      text-decoration: none;
      flex-shrink: 0;
    }

    .nav-links {
      display: flex;
      align-items: center;
      gap: 0.25rem;
      overflow-x: auto;
      scrollbar-width: none;

      &::-webkit-scrollbar {
        display: none;
      }

      .link {
        position: relative;
        padding: 0.45rem 0.75rem;
        font-size: 0.875rem;
        font-weight: 500;
        color: var(--text-secondary);
        text-decoration: none;
        white-space: nowrap;
        border-radius: 6px;
        transition: color 0.15s ease;

        &:hover {
          color: var(--text-primary);
        }

        &.active {
          color: var(--text-primary);
          font-weight: 600;

          &::after {
            content: '';
            position: absolute;
            left: 0.75rem;
            right: 0.75rem;
            bottom: 0;
            height: 2px;
            border-radius: 999px;
            background: var(--accent-9);
          }
        }
      }
    }

    .right {
      display: flex;
      align-items: center;
      gap: 0.4rem;
      flex-shrink: 0;
    }

    .search-slot {
      display: flex;
      align-items: center;
      justify-content: flex-end;

      .input {
        width: min(280px, 46vw);
      }

      .leading {
        flex-shrink: 0;
        color: var(--text-muted);
      }

      .clear {
        flex-shrink: 0;
        border: none;
        background: transparent;
        color: var(--text-muted);
        display: inline-flex;
        align-items: center;
        justify-content: center;
        padding: 2px;
        cursor: pointer;
        border-radius: 999px;
        transition: color 0.14s ease;

        &:hover {
          color: var(--text-primary);
        }
      }
    }

    @media (max-width: 720px) {
      padding: 0 0.9rem;

      .left {
        gap: 0.85rem;
      }

      .nav-links .link {
        padding: 0.4rem 0.55rem;
        font-size: 0.8125rem;
      }
    }
  }

  .page-offset {
    padding-top: 56px;
  }
}

.search-expand-enter-active,
.search-expand-leave-active {
  transition: opacity 0.18s ease, transform 0.18s ease;
}

.search-expand-enter-from,
.search-expand-leave-to {
  opacity: 0;
  transform: translateX(8px);
}
</style>
