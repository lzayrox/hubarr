import { createRouter, createWebHashHistory, createWebHistory } from 'vue-router'
import { getApiBaseUrl } from '../api'
import { platform } from '../providers/platform'
import { appState } from '../state'

const BrandView = () => import('../views/brand/BrandView.vue')
const CatalogView = () => import('../views/catalog/CatalogView.vue')
const DashboardView = () => import('../views/dashboard/DashboardView.vue')
const DiscoverView = () => import('../views/discover/DiscoverView.vue')
const LibraryView = () => import('../views/library/LibraryView.vue')
const LoginView = () => import('../views/LoginView.vue')
const SearchView = () => import('../views/SearchView.vue')
const SetupView = () => import('../views/SetupView.vue')
const WatchView = () => import('../views/WatchView.vue')

export const router = createRouter({
  history: platform.target === 'tizen' ? createWebHashHistory() : createWebHistory(),
  routes: [
    {
      path: '/setup',
      name: 'setup',
      component: SetupView,
      meta: { public: true },
    },
    {
      path: '/login',
      name: 'login',
      component: LoginView,
      meta: { public: true },
    },
    {
      path: '/',
      name: 'discover',
      component: DiscoverView,
    },
    {
      path: '/movie/:id(\\d+)',
      name: 'movie',
      component: DiscoverView,
      meta: { mediaType: 'movie' as const },
    },
    {
      path: '/tv/:id(\\d+)',
      name: 'tv',
      component: DiscoverView,
      meta: { mediaType: 'series' as const },
    },
    {
      path: '/movies',
      name: 'movies',
      component: CatalogView,
      props: { mode: 'movies' },
    },
    {
      path: '/series',
      name: 'series',
      component: CatalogView,
      props: { mode: 'series' },
    },
    {
      path: '/anime',
      name: 'anime',
      component: CatalogView,
      props: { mode: 'anime' },
    },
    {
      path: '/brand/:kind(studio|network)/:id(\\d+)',
      name: 'brand',
      component: BrandView,
    },
    {
      path: '/library',
      name: 'library',
      component: LibraryView,
    },
    {
      path: '/search',
      name: 'search',
      component: SearchView,
    },
    {
      path: '/dashboard',
      redirect: '/dashboard/overview',
      meta: { requiresAdmin: true },
    },
    {
      path: '/dashboard/:section(overview|providers|users|events)',
      name: 'dashboard',
      component: DashboardView,
      meta: { requiresAdmin: true },
    },
    {
      path: '/watch/:type(movie|tv)/:id(\\d+)',
      name: 'watch',
      component: WatchView,
    },
  ],
})

router.beforeEach(async (to) => {
  const needsServerConfig = platform.capabilities.supportsServerSettings && !getApiBaseUrl()
  if (needsServerConfig) {
    return to.name === 'setup' ? true : { name: 'setup', query: { step: 'server' } }
  }

  const switchingServer =
    to.name === 'setup' &&
    platform.capabilities.supportsServerSettings &&
    to.query.step === 'server'

  if (switchingServer) {
    return true
  }

  await appState.auth.checkSession()

  if (appState.auth.setupRequired) {
    return to.name === 'setup' ? true : { name: 'setup' }
  }

  if (to.name === 'setup') {
    return { name: appState.auth.isAuthenticated ? 'discover' : 'login' }
  }

  const isPublic = Boolean(to.meta.public)
  if (!isPublic && !appState.auth.isAuthenticated) {
    return {
      name: 'login',
      query: to.fullPath && to.fullPath !== '/' ? { redirect: to.fullPath } : undefined,
    }
  }

  if (to.name === 'login' && appState.auth.isAuthenticated) {
    return { name: 'discover' }
  }

  if (to.meta.requiresAdmin && !appState.auth.isAdmin) {
    return { name: 'discover' }
  }

  return true
})
