import type { ReactElement } from 'react'
import type { PropsOf } from '@a-cloud/ui/contract'
import { Dot } from '@/ui/kit/Dot'
import { MarkView } from './marks.tsx'
import type { Session } from './session.ts'

type Option = PropsOf<'Select'>['options'][number]

export function leadOf(session: Session, option: Option | undefined): ReactElement | undefined {
  if (!option?.signal && !option?.mark) return undefined
  return (
    <span className="inline-flex shrink-0 items-center gap-1">
      {option.signal ? <Dot signal={option.signal} /> : null}
      {option.mark ? <MarkView session={session} mark={option.mark} links={false} /> : null}
    </span>
  )
}
