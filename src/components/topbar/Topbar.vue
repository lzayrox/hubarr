<script setup lang="ts">
import { Moon, Search, Sun, X } from '@lucide/vue'
import { Button, Input } from '../../ui'
import ProfileMenu from '../profile-menu/ProfileMenu.vue'
import { useTopbar } from './Topbar.controller'

const {
  navItems,
  searchOpen,
  searchText,
  isDark,
  isNavActive,
  openSearch,
  resetSearch,
  submitSearch,
  toggleTheme,
} = useTopbar()
</script>

<template>
  <header class="topbar">
    <div class="left">
      <RouterLink to="/" class="brand">hubarr</RouterLink>
      <nav class="nav-links" aria-label="Primary">
        <RouterLink
          v-for="item in navItems"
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
            @keydown.enter="submitSearch"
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
        :aria-label="isDark ? 'Switch to light mode' : 'Switch to dark mode'"
        :title="isDark ? 'Light mode' : 'Dark mode'"
        @click="toggleTheme"
      >
        <Sun v-if="isDark" :size="18" />
        <Moon v-else :size="18" />
      </Button>

      <ProfileMenu />
    </div>
  </header>
</template>

<style scoped>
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
