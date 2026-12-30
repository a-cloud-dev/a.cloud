import { useSyncExternalStore } from 'react'
import { createSignal } from '@/store'

const written = createSignal()

export const watchStored = written.subscribe

export function readStored(key: string): string | null {
  return localStorage.getItem(key)
}

export function writeStored(key: string, value: string): void {
  localStorage.setItem(key, value)
  written.tell()
}

export function useStoredValue(key: string, fallback: string): string {
  return useSyncExternalStore(written.subscribe, () => localStorage.getItem(key) ?? fallback, () => fallback)
}

export function browserLanguage(): string {
  return navigator.language
}

export function writeCookie(name: string, value: string): void {
  const isSecured = location.protocol === 'https:'
  const kept = isSecured ? `__Host-${name}` : name
  const secure = isSecured ? '; secure' : ''
  document.cookie = `${kept}=${encodeURIComponent(value)}; path=/; max-age=31536000; samesite=lax${secure}`
}

export function setDocumentLanguage(code: string): void {
  document.documentElement.lang = code
}
