import { usePage } from '@inertiajs/react'
import type { Json } from '@a-cloud/ui/protocol'
import { CannotRun, GettingReady, Unopened } from '@/features/plugins/light'
import { useStoredLocale } from '@/i18n/locale'
import { NamedByFrame } from '@/remote/host/named'
import { Owner } from '@/remote/host/owner'
import { RemoteView } from '@/remote/host/RemoteView'
import type { PluginRef } from '@/remote/host/session'
import { usePluginPage } from '@/remote/host/usePluginPage'
import type { Watching } from '@/http/changes'
import type { UnopenedFile } from '@/types/api'

type Shown = { plugin: PluginRef; view: string; data: Json; files?: Record<string, string>; watching?: Watching | null }

type Props = Shown | { preparing: string } | { outdated: string } | { refused: string } | { unopened: UnopenedFile }

export default function View(props: Props) {
  if ('preparing' in props) return <GettingReady plugin={props.preparing} />
  if ('outdated' in props) return <CannotRun plugin={props.outdated} why="outdated" />
  if ('refused' in props) return <CannotRun plugin={props.refused} why="refused" />
  if ('unopened' in props) return <Unopened key={props.unopened.address} file={props.unopened} />
  return <Installed {...props} />
}

function Installed({ plugin, view, data, files, watching }: Shown) {
  usePluginPage({ plugin, files, watching })
  const { errors, me } = usePage().props
  const locale = useStoredLocale()
  return (
    <NamedByFrame value>
      <Owner value={me?.id}>
        <RemoteView key={`${plugin.id}:${view}`} plugin={plugin} shown={{ view, data, errors, locale, files }} />
      </Owner>
    </NamedByFrame>
  )
}
