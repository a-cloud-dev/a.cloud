import { router } from '@inertiajs/react'
import { useEffect } from 'react'
import { createStore, useStore } from '../store'

export type ThemePreference = 'system' | 'light' | 'dark'
export type ResolvedTheme = 'light' | 'dark'

const STORAGE_KEY = 'acloud.theme'
const DARK_QUERY = '(prefers-color-scheme: dark)'

const isPreference = (value: unknown): value is ThemePreference => value === 'system' || value === 'light' || value === 'dark'

function readPreference(): ThemePreference {
  const stored = localStorage.getItem(STORAGE_KEY)
  return isPreference(stored) ? stored : 'system'
}

const preference = createStore(readPreference())

export function resolvedTheme(): ResolvedTheme {
  const chosen = preference.get()
  if (chosen === 'system') return matchMedia(DARK_QUERY).matches ? 'dark' : 'light'
  return chosen
}

const resolved = createStore(resolvedTheme())

function apply(): void {
  const theme = resolvedTheme()
  document.documentElement.dataset.theme = theme
  document.documentElement.classList.toggle('dark', theme === 'dark')
  resolved.set(theme)
}

matchMedia(DARK_QUERY).addEventListener('change', apply)

export const useResolvedTheme = (): ResolvedTheme => useStore(resolved)

export const useThemePreference = (): ThemePreference => useStore(preference)

export function setThemePreference(next: ThemePreference): void {
  if (next === 'system') localStorage.removeItem(STORAGE_KEY)
  else localStorage.setItem(STORAGE_KEY, next)
  preference.set(next)
  apply()
}

export function chooseTheme(next: ThemePreference): void {
  setThemePreference(next)
  router.put('/account/theme', { theme: next }, { preserveScroll: true, preserveState: true, only: ['preferences'] })
}

export function useAccountTheme(stored: string | undefined): void {
  useEffect(() => {
    if (isPreference(stored) && stored !== preference.get()) setThemePreference(stored)
  }, [stored])
}
