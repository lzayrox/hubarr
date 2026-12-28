<script setup lang="ts">
import { ChevronDown, LayoutDashboard, LogOut } from '@lucide/vue'
import { Badge } from '../../ui'
import { useProfileMenu } from './ProfileMenu.controller'

const {
  rootRef,
  open,
  user,
  isAdmin,
  isDashboardActive,
  initial,
  toggleMenu,
  goDashboard,
  handleLogout,
} = useProfileMenu()
</script>

<template>
  <div v-if="user" ref="rootRef" class="profile-menu">
    <button
      type="button"
      :class="['trigger', { open }]"
      :aria-expanded="open"
      aria-haspopup="menu"
      aria-label="Account menu"
      @click="toggleMenu"
    >
      <span class="avatar" aria-hidden="true">{{ initial }}</span>
      <ChevronDown :size="15" class="chevron" />
    </button>

    <Transition name="menu-pop">
      <div v-if="open" class="dropdown" role="menu">
        <div class="header">
          <span class="avatar large" aria-hidden="true">{{ initial }}</span>
          <div class="identity">
            <span class="username">{{ user.username }}</span>
            <Badge :variant="isAdmin ? 'series' : 'neutral'">
              {{ isAdmin ? 'Admin' : 'Member' }}
            </Badge>
          </div>
        </div>

        <template v-if="isAdmin">
          <div class="divider" />
          <div class="section">
            <button
              type="button"
              :class="['item', { active: isDashboardActive }]"
              role="menuitem"
              @click="goDashboard"
            >
              <LayoutDashboard :size="17" class="item-icon" />
              <span>Dashboard</span>
            </button>
          </div>
        </template>

        <div class="divider" />

        <div class="section">
          <button
            type="button"
            class="item danger"
            role="menuitem"
            @click="handleLogout"
          >
            <LogOut :size="17" class="item-icon" />
            <span>Log Out</span>
          </button>
        </div>
      </div>
    </Transition>
  </div>
</template>

<style scoped>
.profile-menu {
  position: relative;
  display: inline-flex;
  align-items: center;
  margin-left: 0.15rem;

  .trigger {
    display: inline-flex;
    align-items: center;
    gap: 0.35rem;
    padding: 0.2rem 0.35rem 0.2rem 0.2rem;
    border: none;
    border-radius: 999px;
    background: transparent;
    color: var(--text-secondary);
    cursor: pointer;
    transition: background 0.15s ease, color 0.15s ease;

    &:hover,
    &.open {
      background: var(--bg-hover);
      color: var(--text-primary);
    }

    &.open .chevron {
      transform: rotate(180deg);
    }
  }

  .avatar {
    width: 32px;
    height: 32px;
    border-radius: 999px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-size: 0.875rem;
    font-weight: 700;
    color: var(--accent-contrast);
    background: var(--accent-9);
    flex-shrink: 0;
    user-select: none;

    &.large {
      width: 44px;
      height: 44px;
      font-size: 1.15rem;
    }
  }

  .chevron {
    transition: transform 0.18s ease;
  }

  .dropdown {
    position: absolute;
    top: calc(100% + 10px);
    right: -0.5rem;
    width: 260px;
    z-index: 60;
    border-radius: 12px;
    background: var(--bg-sidebar);
    box-shadow: 0 20px 44px rgba(0, 0, 0, 0.42), 0 6px 16px rgba(0, 0, 0, 0.22);
    overflow: hidden;

    .header {
      padding: 1rem 1.1rem;
      display: flex;
      align-items: center;
      gap: 0.8rem;
    }

    .identity {
      min-width: 0;
      display: flex;
      flex-direction: column;
      align-items: flex-start;
      gap: 0.3rem;
    }

    .username {
      max-width: 100%;
      font-size: 0.95rem;
      font-weight: 600;
      color: var(--text-primary);
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }

    .divider {
      height: 1px;
      background: var(--border-subtle);
    }

    .section {
      padding: 0.4rem;
      display: flex;
      flex-direction: column;
      gap: 0.15rem;
    }

    .item {
      width: 100%;
      padding: 0.65rem 0.75rem;
      border: none;
      border-radius: 8px;
      background: transparent;
      color: var(--text-secondary);
      font: inherit;
      font-size: 0.875rem;
      font-weight: 500;
      display: flex;
      align-items: center;
      gap: 0.75rem;
      text-align: left;
      cursor: pointer;
      transition: background 0.14s ease, color 0.14s ease;

      &:hover {
        background: var(--bg-hover);
        color: var(--text-primary);
      }

      &.active {
        background: var(--accent-a4);
        color: var(--accent-11);
      }

      &.danger:hover {
        background: rgba(248, 113, 113, 0.14);

        @supports (color: color-mix(in srgb, red, blue)) {
          background: color-mix(in srgb, var(--status-danger) 14%, transparent);
        }
        color: var(--status-danger);
      }
    }

    .item-icon {
      flex-shrink: 0;
    }
  }
}

.menu-pop-enter-active,
.menu-pop-leave-active {
  transition: opacity 0.16s ease, transform 0.18s cubic-bezier(0.22, 1, 0.36, 1);
}

.menu-pop-enter-from,
.menu-pop-leave-to {
  opacity: 0;
  transform: translateY(-6px) scale(0.98);
}
</style>
