import { useLocale, useT, type Locale, type Translator } from '@/i18n'
import { Button } from '@/ui/Button'
import { noticeText } from '@/i18n/notice'
import { Icon, type LucideIcon } from '@/ui/Icon'
import { useFormat } from '@/i18n'
import type { WaitingItem } from './types'
import { CloudIcon, ShieldIcon, UsersIcon } from 'lucide-react'

type Line = { icon: LucideIcon; title: string; detail: string; action: string; href: string }

function lineOf(item: WaitingItem, t: Translator, locale: Locale, bytes: (n: number) => string): Line {
  switch (item.kind) {
    case 'shared':
      return { icon: UsersIcon, title: t('home.waiting.shared', { name: item.name }), detail: t('home.waiting.from', { name: item.by }), action: t('home.waiting.open'), href: item.isDir ? `/files/folders/${item.fileId}` : `/files/shared` }
    case 'notice':
      return { icon: ShieldIcon, title: noticeText(t, locale, item.noticeKind, item.details) ?? item.noticeKind, detail: '', action: t('home.waiting.review'), href: '/account/security' }
    case 'storage':
      return { icon: CloudIcon, title: t('home.waiting.storage', { used: bytes(item.usedBytes), quota: bytes(item.quotaBytes) }), detail: '', action: t('home.waiting.manage'), href: '/files/trash' }
  }
}

export function Waiting({ items }: { items: WaitingItem[] }) {
  const t = useT()
  const locale = useLocale()
  const format = useFormat()
  return (
    <section aria-labelledby="home-waiting">
      <h2 id="home-waiting" className="mb-2 text-base font-semibold">
        {t('home.waiting.title')}
      </h2>
      <ul className="divide-y divide-border">
        {items.map((item) => {
          const line = lineOf(item, t, locale, format.bytes)
          return (
            <li key={item.id} className="flex min-h-row flex-wrap items-center gap-x-3 gap-y-1 -mx-2 px-2 py-2 hover:bg-sidebar">
              <Icon icon={line.icon} size={16} className="text-muted-foreground" />
              <div className="min-w-0 flex-1">
                <p className="text-sm wrap-anywhere">{line.title}</p>
                {line.detail !== '' ? <p className="text-xs text-muted-foreground">{line.detail}</p> : null}
              </div>
              <Button variant="text" compact href={line.href}>
                {line.action}
              </Button>
            </li>
          )
        })}
      </ul>
    </section>
  )
}
