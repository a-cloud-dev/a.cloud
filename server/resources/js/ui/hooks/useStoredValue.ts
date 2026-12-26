import { useSyncExternalStore } from 'react'
import { createSignal } from '../store'

const written = createSignal()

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
  document.cookie = `${name}=${encodeURIComponent(value)}; path=/; max-age=31536000; samesite=lax`
}

export function setDocumentLanguage(code: string): void {
  document.documentElement.lang = code
}
