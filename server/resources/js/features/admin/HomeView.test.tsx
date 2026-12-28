import { renderToStaticMarkup } from 'react-dom/server'
import { expect, test } from 'vitest'
import type { SystemStats } from '@/types/api'
import { HomeView } from './HomeView'
import { adminPages } from './adminPages'

const STATS: SystemStats = { users: 12, admins: 2, groups: 3, teamFolders: 4, files: 1500, storedBytes: 5_000_000_000, sessions: 7, providers: 1, eventsToday: 40, failuresToday: 3, version: '1.2.3' }

test('the dashboard shows every statistic and a shortcut to every other administration page', () => {
  const html = renderToStaticMarkup(<HomeView stats={STATS} />)
  for (const text of ['Users', 'Administrators', 'Groups', 'Team folders', 'Files', 'Sign-in providers', 'Audit events', 'Failed or denied', '1,500', '5 GB']) expect(html).toContain(text)
  expect(html).not.toContain('1.2.3')
  for (const entry of adminPages.slice(1)) expect(html).toContain(`href="${entry.href}"`)
})
