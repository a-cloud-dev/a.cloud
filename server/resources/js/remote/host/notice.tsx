import type { PropsOf } from '@a-cloud/ui/contract'
import { useT } from '@/i18n'
import { Notice } from '@/ui/Notice'
import { PLUGIN_ICON_GLYPHS } from '@/ui/pluginIcons'
import { AvatarMark } from './marks.tsx'
import type { Session } from './session.ts'

export function RemoteNotice({ session, id, props, events }: { session: Session; id: number; props: PropsOf<'Notice'>; events: readonly string[] }) {
  const t = useT()
  return (
    <Notice
      label={`${props.title}, ${t('plugin.from', { name: session.plugin.name })}`}
      title={props.title}
      text={props.text}
      leading={props.avatar ? <AvatarMark session={session} {...props.avatar} size={props.avatar.size ?? 'medium'} showName={false} /> : undefined}
      actions={(props.actions ?? []).map((action) => ({ ...action, icon: action.icon && PLUGIN_ICON_GLYPHS[action.icon] }))}
      onAction={(chosen) => {
        if (events.includes('action')) session.emit(id, 'action', chosen)
      }}
      closeLabel={t('common.close')}
      onClose={events.includes('close') ? () => void session.emit(id, 'close', null) : undefined}
    />
  )
}
