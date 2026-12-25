import { useEffect, useRef, useState, useSyncExternalStore } from 'react'
import { notifyError } from '../../dom/snackbar'
import { useCreated } from '../../hooks/useCreated'
import { RichText, SessionText, type RichTextProps } from '../RichText'
import styles from './CollabText.module.css'
import { createLiveText, type LiveText } from './live'
import { People } from './People'
import type { CollabJoin } from './room'
import type { CollabState } from './state'

export type CollabTextProps = Omit<RichTextProps, 'onChange' | 'onCheck'> & {
  place: string
  join: CollabJoin
  attach: (flush: LiveText['flush']) => () => void
  newName: () => string
  onSave: (value: RichTextProps['value']) => void
}

function Editing({ live, state, ...props }: CollabTextProps & { live: LiveText; state: CollabState }) {
  const editor = useCreated(live.open)
  const canWrite = state.canWrite && !props.readOnly
  useEffect(() => editor.presence.writes(canWrite), [editor, state.self, canWrite])
  useEffect(() => editor.presence.show(state.members, state.self), [editor, state.members, state.self])
  return <SessionText {...props} session={editor.text} shared autoFocus={props.autoFocus || editor.isBack} readOnly={!canWrite} />
}

function Shared({ live, ...props }: CollabTextProps & { live: LiveText }) {
  const state = useSyncExternalStore(live.collab.subscribe, live.collab.current)
  if (!state.isReady) return <RichText {...props} readOnly />
  return (
    <div data-shared-text className={styles.together}>
      <People members={state.members} self={state.self} />
      {state.closed && (
        <p role="status" className="px-2 py-1 text-sm text-destructive">
          {props.labels[`closed.${state.closed}`]}
        </p>
      )}
      <Editing key={state.generation} {...props} live={live} state={state} />
    </div>
  )
}

export function CollabText(props: CollabTextProps) {
  const latest = useRef(props)
  const [live, setLive] = useState<LiveText | null>(null)
  useEffect(() => {
    latest.current = props
  }, [props])
  useEffect(() => {
    const created = createLiveText({
      place: latest.current.place,
      join: latest.current.join,
      value: () => latest.current.value,
      labels: () => latest.current.labels,
      onSave: (value) => latest.current.onSave(value),
      newName: latest.current.newName,
      onRefused: (problem) => notifyError(latest.current.labels[problem]),
    })
    created.collab.start()
    setLive(created)
    const detach = latest.current.attach(created.flush)
    return () => {
      detach()
      created.stop()
    }
  }, [])
  return live ? <Shared {...props} live={live} /> : <RichText {...props} readOnly />
}
