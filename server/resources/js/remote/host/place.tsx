import { useRef, useSyncExternalStore } from 'react'
import { useT } from '@/i18n'
import { useSeen } from '@/ui/hooks/useSeen'
import { Tooltip } from '@/ui/kit/Tooltip'
import type { FileLocation } from '@/types/api'
import type { Session } from './session.ts'

const BETWEEN = ' / '

function FolderPath({ names }: { names: readonly string[] }) {
  const last = names.at(-1)
  const before = names.slice(0, -1).join(BETWEEN)
  return (
    <span className="flex min-w-0 whitespace-pre">
      {before === '' ? null : (
        <>
          <span className="min-w-3 shrink-999 truncate">{before}</span>
          <span className="shrink-0">{BETWEEN}</span>
        </>
      )}
      <span className="truncate">{last}</span>
    </span>
  )
}

export function FilePlaceMark({ session, file }: { session: Session; file: string }) {
  const t = useT()
  const ref = useRef<HTMLSpanElement>(null)
  const id = Number(file)
  const place = useSyncExternalStore(session.places.subscribe, () => session.places.get().get(id))
  useSeen(ref, () => session.places.ask(id))
  const tops: Record<FileLocation['top'], string[]> = { own: [t('nav.myFiles')], shared: [t('nav.shared')], team: [] }
  const shown = place && (place.folders.length > 0 ? place.folders : tops[place.top])
  return (
    <span ref={ref} data-slot="file-place" className="inline-flex max-w-56 min-h-4 min-w-px text-xs text-muted-foreground">
      {place && shown ? (
        <Tooltip label={[...tops[place.top], ...place.folders].join(BETWEEN)}>
          <span className="flex min-w-0">
            <FolderPath names={shown} />
          </span>
        </Tooltip>
      ) : null}
    </span>
  )
}
