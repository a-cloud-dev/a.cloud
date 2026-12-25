import { useT } from '@/i18n'
import { Notice } from '@/ui/Notice'
import { PLUGIN_ICON_GLYPHS } from '@/ui/pluginIcons'
import { AvatarMark } from './marks.tsx'
import { sends, type PartProps } from './part.ts'

export function RemoteNotice({ session, node }: PartProps<'Notice'>) {
  const { props } = node
  const on = sends(session, node)
  const t = useT()
  return (
    <Notice
      label={`${props.title}, ${t('plugin.from', { name: session.plugin.name })}`}
      title={props.title}
      text={props.text}
      leading={props.avatar ? <AvatarMark session={session} {...props.avatar} size={props.avatar.size ?? 'medium'} showName={false} /> : undefined}
      actions={(props.actions ?? []).map((action) => ({ ...action, icon: action.icon && PLUGIN_ICON_GLYPHS[action.icon] }))}
      onAction={(chosen) => on('action', () => chosen)?.()}
      closeLabel={t('common.close')}
      onClose={on('close')}
    />
  )
}
