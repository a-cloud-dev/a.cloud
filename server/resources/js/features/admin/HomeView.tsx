import type { ReactNode } from 'react'
import type { SystemStats } from '@/types/api'
import { useFormat, useT } from '@/i18n'
import { Icon } from '@/ui/Icon'
import { Item, List } from '@/ui/List'
import { Page } from '@/ui/Page'
import { StatTile } from '@/ui/StatTile'
import { adminPages } from './adminPages'
import { ActivityIcon, DatabaseIcon, FileTextIcon, FolderSymlinkIcon, MonitorIcon, ShieldAlertIcon, ShieldIcon, UserCogIcon, UserIcon, UsersRoundIcon, ChevronRightIcon, TagIcon } from 'lucide-react'

function Group({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section aria-label={title} className="mb-6">
      <h2 className="mb-2 text-sm font-medium text-muted-foreground">{title}</h2>
      <div className="grid grid-cols-2 md:grid-cols-4 gap-3">{children}</div>
    </section>
  )
}

export function HomeView({ stats }: { stats: SystemStats }) {
  const t = useT()
  const format = useFormat()
  return (
    <Page title={t('admin.home.title')} tab={t('app.admin')} lead={t('admin.home.lead')}>
      <Group title={t('admin.home.people')}>
        <StatTile icon={UserIcon} label={t('admin.stats.users')} value={format.number(stats.users)} href="/admin/users" />
        <StatTile icon={UserCogIcon} label={t('admin.stats.admins')} value={format.number(stats.admins)} />
        <StatTile icon={UsersRoundIcon} label={t('admin.stats.groups')} value={format.number(stats.groups)} href="/admin/groups" />
        <StatTile icon={MonitorIcon} label={t('admin.stats.sessions')} value={format.number(stats.sessions)} hint={t('admin.stats.sessionsHint')} />
      </Group>
      <Group title={t('admin.home.storage')}>
        <StatTile icon={FileTextIcon} label={t('admin.stats.files')} value={format.number(stats.files)} />
        <StatTile icon={DatabaseIcon} label={t('admin.stats.storage')} value={format.bytes(stats.storedBytes)} />
        <StatTile icon={FolderSymlinkIcon} label={t('admin.stats.teamFolders')} value={format.number(stats.teamFolders)} href="/admin/team-folders" />
      </Group>
      <Group title={t('admin.home.connections')}>
        <StatTile icon={ShieldIcon} label={t('admin.stats.providers')} value={format.number(stats.providers)} href="/admin/sso" />
      </Group>
      <Group title={t('admin.home.activity')}>
        <StatTile icon={ActivityIcon} label={t('admin.stats.events')} value={format.number(stats.eventsToday)} href="/admin/audit" />
        <StatTile icon={ShieldAlertIcon} label={t('admin.stats.failures')} value={format.number(stats.failuresToday)} hint={t('admin.stats.failuresHint')} />
        <StatTile icon={TagIcon} label={t('admin.stats.version')} value={stats.version} />
      </Group>
      <section aria-label={t('admin.home.manage')}>
        <h2 className="mb-2 text-sm font-medium text-muted-foreground">{t('admin.home.manage')}</h2>
        <List label={t('admin.home.manage')}>
          {adminPages.slice(1).map((entry) => (
            <Item
              key={entry.href}
              href={entry.href}
              icon={entry.icon}
              title={t(entry.label)}
              description={t(entry.body)}
              trailing={<Icon icon={ChevronRightIcon} size={16} className="text-subtle" />}
            />
          ))}
        </List>
      </section>
    </Page>
  )
}
