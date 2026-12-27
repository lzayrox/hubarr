export type ToastTone = 'ok' | 'info' | 'warn' | 'error'

export interface ToastItem {
  id: number
  tone: ToastTone
  message: string
  durationMs: number
}

const MAX_TOASTS = 4

export class NotificationsState {
  items: ToastItem[] = []
  private nextId = 1
  private timers = new Map<number, number>()

  push(message: string, tone: ToastTone = 'info', durationMs = 4200): number {
    const id = this.nextId++
    this.items.push({ id, tone, message, durationMs })
    if (this.items.length > MAX_TOASTS) {
      const oldest = this.items[0]
      if (oldest) this.dismiss(oldest.id)
    }
    if (durationMs > 0 && typeof window !== 'undefined') {
      const timer = window.setTimeout(() => this.dismiss(id), durationMs)
      this.timers.set(id, timer)
    }
    return id
  }

  success(message: string, durationMs = 4200): number {
    return this.push(message, 'ok', durationMs)
  }

  error(message: string, durationMs = 5500): number {
    return this.push(message, 'error', durationMs)
  }

  warn(message: string, durationMs = 4800): number {
    return this.push(message, 'warn', durationMs)
  }

  info(message: string, durationMs = 4000): number {
    return this.push(message, 'info', durationMs)
  }

  dismiss(id: number): void {
    const timer = this.timers.get(id)
    if (timer !== undefined) {
      window.clearTimeout(timer)
      this.timers.delete(id)
    }
    const index = this.items.findIndex((item) => item.id === id)
    if (index !== -1) {
      this.items.splice(index, 1)
    }
  }
}
