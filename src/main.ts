import { createApp } from 'vue'
import { setUnauthorizedHandler } from './api'
import App from './App.vue'
import { router } from './router'
import { appState } from './state'
import './style.css'

appState.theme.apply()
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
