import { useState } from 'react'
import { useFed } from '@/remote/host/useFed'
import { useFramed } from '@/remote/host/useFramed'
import { Ribbon } from '@/ui/ribbon/Ribbon'
import { createValues } from '@/ui/ribbon/values'
import { usePageFiles, type PartProps } from './part.ts'
import { fileAddress, type Session } from './session.ts'
import { stateNode } from './stateNode.ts'

export function RibbonPart({ session, node }: PartProps<'Ribbon'>) {
  const files = usePageFiles(session)
  const [values] = useState(() => createValues())
  useFed(session.subscribe, () => stateNode(session, node.id, 'RibbonState')?.props, values.take)
  const framed = useFramed()
  const send = (name: string, detail: Parameters<Session['emit']>[2]) => {
    if (node.events.includes(name)) void session.emit(node.id, name, detail)
  }
  const wiring = {
    values,
    command: (id: string, value?: string) => send('command', value === undefined ? { id } : { id, value }),
    preview: (id: string, value: string | null) => framed(id, () => send('preview', { id, value })),
    picture: (file: string) => fileAddress(files, file),
  }
  return <Ribbon wiring={wiring} label={node.props.label} tabs={node.props.tabs} file={node.props.file} onFile={() => send('file', null)} onTab={(id) => send('tab', id)} />
}
