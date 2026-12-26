import { router } from '@inertiajs/react'
import type { NoticeView } from '@/types/api'
import { useFormat, useLocale, useT } from '@/i18n'
import { noticeText, OWN_PASSWORD } from '@/i18n/notice'
import { Button } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { Item, List } from '@/ui/List'
import { CircleAlertIcon, InfoIcon } from 'lucide-react'

export function NoticesCard({ notices }: { notices: NoticeView[] }) {
  const t = useT()
  const locale = useLocale()
  const format = useFormat()
  if (notices.length === 0) return null
  const unread = notices.some((notice) => !notice.isRead)
  return (
    <Card
      title={t('notices.title')}
      description={t('notices.body')}
      actions={
        unread ? (
          <Button variant="outlined" compact onClick={() => router.post('/account/notices/read', {}, { preserveScroll: true, only: ['security', 'notifications'] })}>
            {t('notices.read')}
          </Button>
        ) : null
      }
    >
      <List plain label={t('notices.title')}>
        {notices.map((notice) => (
          <Item
            key={notice.id}
            icon={notice.isRead ? InfoIcon : CircleAlertIcon}
            title={noticeText(t, locale, notice.kind, notice.details) ?? notice.message}
            description={format.dateTime(notice.createdAt)}
            trailing={
              notice.kind === OWN_PASSWORD ? (
                <Button variant="text" compact onClick={() => router.visit(`/account/apps?for=${encodeURIComponent(notice.details.app ?? '')}`)}>
                  {t('notices.ownPassword.make')}
                </Button>
              ) : undefined
            }
          />
        ))}
      </List>
    </Card>
  )
}
