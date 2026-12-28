import { request } from './http'
import type {
  LoginPayload,
  LoginResponse,
  MeResponse,
  SetupJellyfinPayload,
  SetupJellyfinResponse,
  SetupStatusResponse,
} from './types'

export const setupApi = {
  status: () => request<SetupStatusResponse>('/api/v1/setup/status', { skipUnauthorized: true }),

  configureMediaServer: (payload: SetupJellyfinPayload) =>
    request<SetupJellyfinResponse>('/api/v1/setup/jellyfin', {
      method: 'POST',
      body: JSON.stringify(payload),
      skipUnauthorized: true,
    }),
}

export const authApi = {
  login: (payload: LoginPayload) =>
    request<LoginResponse>('/api/v1/auth/login', {
      method: 'POST',
      body: JSON.stringify(payload),
      skipUnauthorized: true,
    }),

  logout: () =>
    request<void>('/api/v1/auth/logout', {
      method: 'POST',
      skipUnauthorized: true,
    }),

  me: () => request<MeResponse>('/api/v1/auth/me', { skipUnauthorized: true }),
}
