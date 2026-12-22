export type KeyInput = { key: string; shiftKey: boolean; isComposing: boolean }

export type KeyAction = 'send' | 'newline' | 'pick' | 'next' | 'previous' | 'close' | 'cancel' | null

export function keyAction(input: KeyInput, suggestions: boolean): KeyAction {
  if (input.isComposing) return null
  if (suggestions) {
    if (input.key === 'Enter' || input.key === 'Tab') return 'pick'
    if (input.key === 'ArrowDown') return 'next'
    if (input.key === 'ArrowUp') return 'previous'
    if (input.key === 'Escape') return 'close'
  }
  if (input.key === 'Escape') return 'cancel'
  if (input.key === 'Enter') return input.shiftKey ? 'newline' : 'send'
  return null
}

export const TYPING_INTERVAL_MS = 4000

export function shouldPing(lastPing: number | null, now: number): boolean {
  return lastPing === null || now - lastPing >= TYPING_INTERVAL_MS
}

export type Readiness = { text: string; attachments: number; busy: boolean; uploading: boolean; disabled: boolean }

export function canSubmit({ text, attachments, busy, uploading, disabled }: Readiness): boolean {
  return !busy && !uploading && !disabled && (text.trim() !== '' || attachments > 0)
}

export function wrapIndex(index: number, step: number, length: number): number {
  return length === 0 ? 0 : (index + step + length) % length
}
