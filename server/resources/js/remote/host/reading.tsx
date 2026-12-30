import { useEffect, useEffectEvent, useState } from 'react'
import type { ReadingView } from '@/types/api'
import { kindWords } from '@/i18n/readingKinds'
import { useT } from '@/i18n'
import { httpApi } from '@/http/client'
import { Button } from '@/ui/Button'
import { useSettled } from '@/ui/SettledButton'
import { Dialog } from '@/ui/Dialog'
import { Checkbox } from '@/ui/Fields'
import { notifyFailure } from '@/ui/dom/signedOutNotice'
import type { PartProps } from './part.ts'
import type { Session } from './session.ts'
import { settled } from './readingAsk.ts'

const asked = new WeakSet<Session>()
const sharedTicked = new WeakMap<Session, boolean>()

export function RemoteReadingRequest({ session, node: { id, props, events } }: PartProps<'ReadingRequest'>) {
  const t = useT()
  const [asking, setAsking] = useState<ReadingView | null>(null)
  const [ticked, setTicked] = useState<boolean | null>(null)
  const withShared = ticked ?? sharedTicked.get(session) ?? false
  const isSettled = useSettled(asking !== null && props.open === true)
  const emit = (name: 'answer' | 'close', detail: { given: boolean } | null) => {
    if (events.includes(name)) session.emit(id, name, detail)
  }
  const finish = (given: boolean) => {
    setAsking(null)
    emit('answer', { given })
    emit('close', null)
  }
  const notNow = () => {
    setAsking(null)
    emit('close', null)
  }
  const look = useEffectEvent((isStale: () => boolean) => {
    const isPressed = session.isPressed()
    void httpApi.reading(session.plugin.id).then((found) => {
      if (isStale()) return
      const next = settled(found, { isPressed, hasAsked: asked.has(session) })
      if (next === 'ask') {
        asked.add(session)
        setAsking(found)
      }
      else if (next === 'leave') emit('close', null)
      else finish(next === 'given')
    }, notifyFailure)
  })
  useEffect(() => {
    if (!props.open) return
    let isStale = false
    look(() => isStale)
    return () => {
      isStale = true
    }
  }, [props.open])
  if (!props.open || !asking) return null
  const choose = (allow: boolean) =>
    httpApi.chooseReading(session.plugin.id, { allow, kinds: asking.asks, withShared }).then(() => finish(allow), notifyFailure)
  const { name } = session.plugin
  return (
    <Dialog
      onClose={notNow}
      title={t('reading.title', { name })}
      description={t('reading.body', { name, kinds: kindWords(t, asking.asks) })}
      actions={
        <>
          <Button variant="text" disabled={!isSettled} onClick={notNow}>{t('reading.notNow')}</Button>
          <Button variant="text" disabled={!isSettled} onClick={() => void choose(false)}>{t('reading.refuse')}</Button>
          <Button variant="filled" disabled={!isSettled} onClick={() => void choose(true)}>{t('reading.allow')}</Button>
        </>
      }
    >
      <div className="flex flex-col gap-2 text-sm">
        {asking.why ? <p>{t('reading.why', { why: asking.why })}</p> : null}
        <Checkbox label={t('reading.withShared')} checked={withShared} onChange={(event) => {
          sharedTicked.set(session, event.target.checked)
          setTicked(event.target.checked)
        }} />
        {asking.inAgentKeys ? <p className="text-muted-foreground">{t('reading.leavesAgents')}</p> : null}
      </div>
    </Dialog>
  )
}
