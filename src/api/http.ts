const STORAGE_KEY = 'hubarr.apiBaseUrl'
const SESSION_TOKEN_KEY = 'hubarr.sessionToken'
const DEVICE_ID_KEY = 'hubarr.deviceId'

let unauthorizedHandler: (() => void) | null = null

/** Error raised by failed HTTP calls preserving the upstream status code. */
export class ApiError extends Error {
  constructor(
    public readonly status: number,
    message: string,
  ) {
    super(message)
    this.name = 'ApiError'
  }
}

/** Registers a callback invoked whenever a protected API request returns HTTP 401. */
export function setUnauthorizedHandler(handler: (() => void) | null): void {
  unauthorizedHandler = handler
}

/** Stores or clears an optional Bearer token used by desktop/remote clients. */
export function setSessionToken(token: string | null): void {
  if (typeof localStorage === 'undefined') return
  if (token) {
    localStorage.setItem(SESSION_TOKEN_KEY, token)
  } else {
    localStorage.removeItem(SESSION_TOKEN_KEY)
  }
}

function getSessionToken(): string | null {
  if (typeof localStorage === 'undefined') return null
  return localStorage.getItem(SESSION_TOKEN_KEY)?.trim() || null
}

function createDeviceId(): string {
  if (typeof crypto !== 'undefined' && typeof crypto.randomUUID === 'function') {
    return crypto.randomUUID()
  }
  return `dev-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 12)}`
}

/** Returns a stable per-installation device identifier persisted in `localStorage`. */
export function getDeviceId(): string {
  if (typeof localStorage === 'undefined') return createDeviceId()
  const existing = localStorage.getItem(DEVICE_ID_KEY)?.trim()
  if (existing) return existing
  const generated = createDeviceId()
  localStorage.setItem(DEVICE_ID_KEY, generated)
  return generated
}

/** Returns the active backend base URL (empty for same-origin web, configurable for desktop). */
export function getApiBaseUrl(): string {
  const saved = typeof localStorage !== 'undefined' ? localStorage.getItem(STORAGE_KEY) : null
  const raw = saved?.trim() || import.meta.env.VITE_API_BASE_URL?.trim() || ''
  return raw.replace(/\/+$/, '')
}

/** Saves or clears the backend base URL override used by desktop/remote clients. */
export function setApiBaseUrl(url: string): void {
  const normalized = url.trim().replace(/\/+$/, '')
  if (normalized) {
    localStorage.setItem(STORAGE_KEY, normalized)
  } else {
    localStorage.removeItem(STORAGE_KEY)
  }
}

/** Returns HTTP Authorization headers formatted for native players such as `libmpv`. */
export function getAuthHeaders(): string[] {
  const token = getApiBaseUrl() ? getSessionToken() : null
  return token ? [`Authorization: Bearer ${token}`] : []
}

export function getAuthorizationHeader(): Record<string, string> {
  const token = getApiBaseUrl() ? getSessionToken() : null
  return token ? { Authorization: `Bearer ${token}` } : {}
}

/** Executes a JSON request against the active backend API base URL. */
export async function request<T>(
  path: string,
  init?: RequestInit & { skipUnauthorized?: boolean },
): Promise<T> {
  const url = `${getApiBaseUrl()}${path}`
  const { skipUnauthorized, ...fetchInit } = init ?? {}
  const headers: Record<string, string> = {
    'Content-Type': 'application/json',
    ...getAuthorizationHeader(),
    ...(fetchInit.headers as Record<string, string> | undefined),
  }

  const response = await fetch(url, {
    ...fetchInit,
    credentials: 'same-origin',
    headers,
  })

  if (!response.ok) {
    let message = `HTTP ${response.status}`
    try {
      const body = (await response.json()) as { error?: string }
      if (body?.error) message = body.error
    } catch {
      const text = await response.text().catch(() => '')
      if (text) message = text
    }
    if (response.status === 401 && !skipUnauthorized) {
      unauthorizedHandler?.()
    }
    throw new ApiError(response.status, message)
  }

  if (response.status === 204) {
    return undefined as T
  }

  return (await response.json()) as T
}

export function appendMediaToken(url: string): string {
  const token = getApiBaseUrl() ? getSessionToken() : null
  if (!token) return url
  const separator = url.includes('?') ? '&' : '?'
  return `${url}${separator}token=${encodeURIComponent(token)}`
}

/** Resolves a backend-relative media stream path against the configured API base URL. */
export function resolveApiUrl(path: string): string {
  if (/^https?:\/\//i.test(path)) return path
  return appendMediaToken(`${getApiBaseUrl()}${path}`)
}

/** Converts unknown API or transport errors into a user-facing message. */
export function formatApiError(err: unknown): string {
  if (err instanceof Error) return err.message
  if (typeof err === 'string') return err
  return 'Unexpected error'
}
