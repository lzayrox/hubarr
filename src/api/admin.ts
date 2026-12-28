import { request } from './http'
import type {
  CreateUserPayload,
  ManagedUser,
  ProviderKind,
  ProviderStatus,
  TestProviderPayload,
  TestProviderResponse,
  UpdateProviderPayload,
} from './types'

export const adminApi = {
  providers: {
    list: () => request<ProviderStatus[]>('/api/v1/admin/providers'),

    update: (provider: ProviderKind, payload: UpdateProviderPayload) =>
      request<ProviderStatus>(`/api/v1/admin/providers/${encodeURIComponent(provider)}`, {
        method: 'PUT',
        body: JSON.stringify(payload),
      }),

    reset: (provider: ProviderKind) =>
      request<ProviderStatus>(`/api/v1/admin/providers/${encodeURIComponent(provider)}`, {
        method: 'DELETE',
      }),

    test: (provider: ProviderKind, payload: TestProviderPayload = {}) =>
      request<TestProviderResponse>(
        `/api/v1/admin/providers/${encodeURIComponent(provider)}/test`,
        {
          method: 'POST',
          body: JSON.stringify(payload),
        },
      ),
  },

  users: {
    list: () => request<ManagedUser[]>('/api/v1/admin/users'),

    create: (payload: CreateUserPayload) =>
      request<ManagedUser>('/api/v1/admin/users', {
        method: 'POST',
        body: JSON.stringify(payload),
      }),

    delete: (userId: string) =>
      request<void>(`/api/v1/admin/users/${encodeURIComponent(userId)}`, {
        method: 'DELETE',
      }),
  },
}
