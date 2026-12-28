import {
  api,
  ApiError,
  formatApiError,
  getApiBaseUrl,
  getDeviceId,
  setSessionToken,
  type AuthenticatedUser,
} from '../api'
import { platform } from '../providers/platform'

export class AuthState {
  user: AuthenticatedUser | null = null
  setupRequired = false
  defaultJellyfinUrl = 'http://jellyfin:8096'
  checked = false
  loading = false
  error: string | null = null

  private inflightCheck: Promise<void> | null = null

  get isAuthenticated(): boolean {
    return this.user !== null
  }

  get isAdmin(): boolean {
    return this.user?.is_admin === true
  }

  async checkSession(force = false): Promise<void> {
    if (this.checked && !force) return
    if (this.inflightCheck) return this.inflightCheck

    this.inflightCheck = (async () => {
      try {
        const status = await api.setup.status()
        this.setupRequired = status.setup_required
        this.defaultJellyfinUrl = status.default_jellyfin_url || this.defaultJellyfinUrl
        if (this.setupRequired) {
          this.user = null
          setSessionToken(null)
          return
        }
      } catch {
        this.setupRequired = false
      }

      try {
        const res = await api.auth.me()
        this.user = res.user
      } catch (err) {
        if (err instanceof ApiError && err.status === 401) {
          this.user = null
          setSessionToken(null)
        } else {
          this.user = null
        }
      } finally {
        this.checked = true
        this.inflightCheck = null
      }
    })()

    return this.inflightCheck
  }

  async completeSetup(baseUrl: string, apiKey: string): Promise<{ ok: boolean; serverName: string | null }> {
    this.loading = true
    this.error = null
    try {
      const res = await api.setup.configureMediaServer({ base_url: baseUrl, api_key: apiKey })
      this.setupRequired = false
      this.checked = true
      return { ok: res.ok, serverName: res.server_name }
    } catch (err) {
      this.error = formatApiError(err)
      return { ok: false, serverName: null }
    } finally {
      this.loading = false
    }
  }

  async login(username: string, password: string): Promise<boolean> {
    this.loading = true
    this.error = null
    try {
      const res = await api.auth.login({
        username,
        password,
        device_id: getDeviceId(),
        device_name: `hubarr-${platform.target}`,
      })
      this.user = res.user
      this.checked = true
      if (getApiBaseUrl()) {
        setSessionToken(res.token)
      }
      return true
    } catch (err) {
      this.error = formatApiError(err)
      return false
    } finally {
      this.loading = false
    }
  }

  async logout(): Promise<void> {
    try {
      await api.auth.logout()
    } catch {
      void 0
    } finally {
      this.clearLocalSession()
    }
  }

  clearLocalSession(): void {
    this.user = null
    this.checked = true
    setSessionToken(null)
  }
}
