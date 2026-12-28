<script setup lang="ts">
import { computed } from 'vue'
import { useRoute } from 'vue-router'
import { Topbar } from './components'
import { ToastContainer } from './ui'

const route = useRoute()

const showTopbar = computed(
  () => route.name !== 'watch' && route.name !== 'login' && route.name !== 'setup',
)
</script>

<template>
  <div class="app-shell">
    <Topbar v-if="showTopbar" />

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

  .page-offset {
    padding-top: 56px;
  }
}
</style>
