import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { appState, uiState } from '../../state'

/** Controller composable managing ProfileMenu visibility, navigation, and logout. */
export function useProfileMenu() {
  const route = useRoute()
  const router = useRouter()

  const rootRef = ref<HTMLElement | null>(null)
  const open = computed(() => uiState.menu.is('profile'))
  const user = computed(() => appState.auth.user)
  const isAdmin = computed(() => appState.auth.isAdmin)
  const isDashboardActive = computed(() => route.name === 'dashboard')
  const initial = computed(() => {
    const name = user.value?.username.trim() ?? ''
    return name ? name.charAt(0).toUpperCase() : '?'
  })

  function toggleMenu(): void {
    uiState.menu.toggle('profile')
  }

  function closeMenu(): void {
    if (uiState.menu.is('profile')) {
      uiState.menu.close()
    }
  }

  function goDashboard(): void {
    closeMenu()
    void router.push({ name: 'dashboard', params: { section: 'overview' } })
  }

  async function handleLogout(): Promise<void> {
    closeMenu()
    await appState.auth.logout()
    await router.replace({ name: 'login' })
  }

  function onPointerDown(event: PointerEvent): void {
    if (!open.value) return
    const target = event.target as Node | null
    if (rootRef.value && target && !rootRef.value.contains(target)) {
      closeMenu()
    }
  }

  watch(
    () => route.fullPath,
    () => {
      closeMenu()
    },
  )

  onMounted(() => {
    document.addEventListener('pointerdown', onPointerDown)
  })

  onUnmounted(() => {
    document.removeEventListener('pointerdown', onPointerDown)
    closeMenu()
  })

  return {
    rootRef,
    open,
    user,
    isAdmin,
    isDashboardActive,
    initial,
    toggleMenu,
    goDashboard,
    handleLogout,
  }
}
