import { router } from '@inertiajs/react'
import type { PropsOf } from '@a-cloud/ui/contract'
import { useT } from '@/i18n'
import { Crumbs } from '@/ui/Crumbs'
import type { Session } from './session.ts'

export function RemoteCrumbs({ session, props }: { session: Session; props: PropsOf<'Crumbs'> }) {
  const t = useT()
  const items = props.items.map((item, index) => ({ id: String(index), label: item.label, href: item.to === undefined ? undefined : (session.link(item.to) ?? undefined) }))
  return <Crumbs label={props.label} items={items} more={{ label: t('plugin.crumbs.more'), onOpen: (href) => router.visit(href) }} />
}
