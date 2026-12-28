import { request } from './http'
import type { CreateRequest, MediaRequest, MediaType } from './types'

export const requestsApi = {
  list: () => request<MediaRequest[]>('/api/v1/requests'),

  create: (payload: CreateRequest) =>
    request<MediaRequest>('/api/v1/requests', {
      method: 'POST',
      body: JSON.stringify(payload),
    }),
}

export const automationApi = {
  search: (mediaType: MediaType, id: number) =>
    request<{ ok: boolean; media_type: MediaType; arr_id: number }>(
      `/api/v1/arr/${mediaType}/${id}/search`,
      { method: 'POST' },
    ),
}
