import { router } from '@inertiajs/react'
import { useT } from '@/i18n'
import { Crumbs } from '@/ui/Crumbs'
import type { PartProps } from './part.ts'

export function RemoteCrumbs({ session, node: { props } }: PartProps<'Crumbs'>) {
  const t = useT()
  const items = props.items.map((item, index) => ({ id: String(index), label: item.label, href: item.to === undefined ? undefined : (session.link(item.to) ?? undefined) }))
  return <Crumbs label={props.label} items={items} more={{ label: t('plugin.crumbs.more'), onOpen: (href) => router.visit(href) }} />
}
