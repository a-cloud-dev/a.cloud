import type { ReactNode } from 'react'
import { usePage } from '@inertiajs/react'
import { suiteBottom } from '@/apps/registry'
import { useLauncher } from '@/apps/launcher'
import { HomeShell } from '@/features/shell'
import { useT } from '@/i18n'

export default function HomeLayout({ children }: { children: ReactNode }) {
  const t = useT()
  const { url } = usePage()
  const path = new URL(url, 'http://local').pathname
  const { apps } = useLauncher()
  return (
    <HomeShell apps={apps} bottomItems={suiteBottom(path, t)}>
      {children}
    </HomeShell>
  )
}
