import { useT } from '@/i18n'
import { useCardInFront } from '@/ui/cardsInFront'
import { Notice } from '@/ui/Notice'
import { PLUGIN_ICON_GLYPHS } from '@/ui/pluginIcons'
import { AvatarMark } from './marks.tsx'
import { followLink, linkOf } from './linkOf.ts'
import { sends, type PartProps } from './part.ts'

export function RemoteNotice({ session, node }: PartProps<'Notice'>) {
  const { props } = node
  useCardInFront(props.actions?.length ? session.plugin.id : null)
  const on = sends(session, node)
  const act = (id: string) => {
    const to = props.actions?.find((action) => action.id === id)?.to
    const href = linkOf(session, to)
    if (href !== null) followLink(session, href)
    on('action', () => id)?.()
  }
  const t = useT()
  return (
    <Notice
      label={`${props.title}, ${t('plugin.from', { name: session.plugin.name })}`}
      title={props.title}
      text={props.text}
      leading={props.avatar ? <AvatarMark session={session} {...props.avatar} size={props.avatar.size ?? 'medium'} showName={false} /> : undefined}
      actions={(props.actions ?? []).map((action) => ({ ...action, icon: action.icon && PLUGIN_ICON_GLYPHS[action.icon] }))}
      onAction={act}
      onClose={on('close')}
    />
  )
}
