import { adminApi } from './admin'
import { authApi, setupApi } from './auth'
import { catalogApi } from './catalog'
import { playbackApi } from './playback'
import { automationApi, requestsApi } from './requests'
import { syncApi } from './sync'

/** Domain-grouped backend API client. */
export const api = {
  health: syncApi.health,
  setup: setupApi,
  auth: authApi,
  catalog: catalogApi,
  requests: requestsApi,
  automation: automationApi,
  sync: syncApi,
  admin: adminApi,
  playback: playbackApi,
}

export {
  ApiError,
  formatApiError,
  getApiBaseUrl,
  getAuthHeaders,
  getDeviceId,
  resolveApiUrl,
  setApiBaseUrl,
  setSessionToken,
  setUnauthorizedHandler,
} from './http'
export { mediaImageUrl, mediaSubtitleAssUrl, mediaSubtitleUrl } from './media'
export type * from './types'
