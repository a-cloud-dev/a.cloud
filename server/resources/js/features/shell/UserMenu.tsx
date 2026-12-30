import { router } from '@inertiajs/react'
import type { Me } from '@/types/api'
import { useT } from '@/i18n'
import { LOCALES, setLocale, useLocale, type Locale } from '@/i18n'
import { chooseTheme, useThemePreference, type ThemePreference } from '@/ui/theme'
import { Avatar, AvatarButton, avatarUrl } from '@/ui/Avatar'
import { Menu, type MenuEntry } from '@/ui/Menu'
import { openOverlay } from './overlayState'
import { signOut } from './signOut'
import { ContrastIcon, GlobeIcon, InfoIcon, KeyboardIcon, LogOutIcon, MoonIcon, SettingsIcon, SunIcon, UserCogIcon } from 'lucide-react'

const NAMES: Record<Locale, string> = { en: 'English', de: 'Deutsch' }

type Settings = { label: string; open: () => void }

export function useAccountEntries(me: Me, settings?: Settings): MenuEntry[] {
  const t = useT()
  const locale = useLocale()
  const theme = useThemePreference()
  const themes: { id: ThemePreference; label: string }[] = [
    { id: 'system', label: t('theme.system') },
    { id: 'light', label: t('theme.light') },
    { id: 'dark', label: t('theme.dark') },
  ]
  return [
    {
      kind: 'node',
      id: 'who',
      node: (
        <div className="flex items-center gap-3 py-1">
          <Avatar name={me.displayName} id={me.id} size={32} src={avatarUrl(me.id, me.avatarVersion)} />
          <div className="min-w-0">
            <p className="truncate text-sm font-medium">{me.displayName}</p>
            {me.showsPosition && me.title ? <p className="truncate text-xs">{me.title}</p> : null}
            <p className="truncate text-xs text-muted-foreground">{me.email ?? me.username}</p>
          </div>
        </div>
      ),
    },
    { kind: 'separator', id: 'sep-who' },
    ...(settings ? [{ id: 'settings', label: settings.label, icon: SettingsIcon, onSelect: settings.open }] : []),
    { id: 'account', label: t('user.manage'), icon: UserCogIcon, onSelect: () => router.visit('/account') },
    { id: 'language', label: t('shell.language'), icon: GlobeIcon, submenu: LOCALES.map((code) => ({ id: code, label: NAMES[code], checked: code === locale, onSelect: () => setLocale(code) })) },
    { id: 'theme', label: t('account.appearance.theme'), icon: theme === 'dark' ? MoonIcon : theme === 'light' ? SunIcon : ContrastIcon, submenu: themes.map((entry) => ({ id: entry.id, label: entry.label, checked: entry.id === theme, onSelect: () => chooseTheme(entry.id) })) },
    { id: 'shortcuts', label: t('shell.shortcuts'), icon: KeyboardIcon, shortcut: '?', onSelect: () => openOverlay('help') },
    { id: 'about', label: t('about.title'), icon: InfoIcon, onSelect: () => router.visit('/about') },
    { kind: 'separator', id: 'sep-out' },
    { id: 'signout', label: t('user.signOut'), icon: LogOutIcon, onSelect: () => void signOut(me.id) },
  ]
}

export function UserMenu({ me, settings }: { me: Me; settings?: Settings }) {
  const label = useT()('user.menu', { name: me.displayName })
  const entries = useAccountEntries(me, settings)
  return <Menu align="end" entries={entries} trigger={<AvatarButton name={me.displayName} id={me.id} src={avatarUrl(me.id, me.avatarVersion)} label={label} className="ml-1" />} />
}
