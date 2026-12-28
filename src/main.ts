import { createApp } from 'vue'
import { setUnauthorizedHandler } from './api'
import App from './App.vue'
import { inputProvider } from './providers/input'
import { router } from './router'
import { appState, uiState } from './state'
import './style.css'

appState.theme.apply()
inputProvider.start({
  onBack: () => {
    if (router.currentRoute.value.name === 'discover' || router.currentRoute.value.name === 'setup') {
      inputProvider.exitApp()
      return
    }
    router.back()
  },
  onExit: () => {
    inputProvider.exitApp()
  },
})

inputProvider.subscribe((event) => {
  if (event.action === 'back') {
    return uiState.handleBack()
  }
  return false
})

router.afterEach(() => {
  inputProvider.onRouteChanged()
})
setUnauthorizedHandler(() => {
  appState.auth.clearLocalSession()
  const current = router.currentRoute.value
  if (current.name !== 'login') {
    void router.replace({
      name: 'login',
      query: current.fullPath && current.fullPath !== '/' ? { redirect: current.fullPath } : undefined,
    })
  }
})
createApp(App).use(router).mount('#app')
