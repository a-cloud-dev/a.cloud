import { useT } from '@/i18n'
import { SegmentedControl } from '@/ui/SegmentedControl'
import { chooseTheme, useThemePreference, type ThemePreference } from '@/ui/theme'
import { ContrastIcon, MoonIcon, SunIcon } from 'lucide-react'

export function ThemeChoice() {
  const t = useT()
  return (
    <SegmentedControl<ThemePreference>
      label={t('account.appearance.theme')}
      value={useThemePreference()}
      onChange={chooseTheme}
      items={[
        { id: 'system', icon: ContrastIcon, label: t('theme.system') },
        { id: 'light', icon: SunIcon, label: t('theme.light') },
        { id: 'dark', icon: MoonIcon, label: t('theme.dark') },
      ]}
    />
  )
}
