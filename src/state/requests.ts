import { api, formatApiError, type CreateRequest, type MediaRequest } from '../api'

export class RequestsState {
  items: MediaRequest[] = []
  loading = false
  submitting = false
  error: string | null = null

  async load(silent = false): Promise<void> {
    if (!silent) this.loading = true
    this.error = null
    try {
      this.items = await api.requests.list()
    } catch (err) {
      this.error = formatApiError(err)
    } finally {
      if (!silent) this.loading = false
    }
  }

  async create(payload: CreateRequest): Promise<MediaRequest | null> {
    this.submitting = true
    this.error = null
    try {
      const created = await api.requests.create(payload)
      this.items.unshift(created)
      return created
    } catch (err) {
      this.error = formatApiError(err)
      return null
    } finally {
      this.submitting = false
    }
  }
}
