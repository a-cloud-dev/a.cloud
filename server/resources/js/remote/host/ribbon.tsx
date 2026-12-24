import { useState } from 'react'
import { useT } from '@/i18n'
import { useFed } from '@/ui/hooks/useFed'
import { useFramed } from '@/ui/hooks/useFramed'
import { Ribbon } from '@/ui/ribbon/Ribbon'
import { createValues, type RibbonTexts } from '@/ui/ribbon/values'
import type { TreeNode } from '@a-cloud/ui/check'
import { fileAddress, type Session } from './session.ts'

type Node = Extract<TreeNode, { type: 'Ribbon' }>

function stateOf(session: Session, id: number) {
  for (const child of session.node(id)?.children ?? []) {
    const node = typeof child === 'string' ? undefined : session.node(child)
    if (node?.type === 'RibbonState') return node.props
  }
  return undefined
}

function useTexts(): RibbonTexts {
  const t = useT()
  return {
    fold: t('ribbon.fold'),
    unfold: t('ribbon.unfold'),
    mixed: t('ribbon.mixed'),
    options: (label) => t('ribbon.options', { label }),
    size: (columns, rows) => t('ribbon.size', { columns, rows }),
    decrease: (label) => t('ribbon.decrease', { label }),
    increase: (label) => t('ribbon.increase', { label }),
  }
}

export function RibbonPart({ session, node }: { session: Session; node: Node }) {
  const texts = useTexts()
  const [values] = useState(() => createValues())
  useFed(session.subscribe, () => stateOf(session, node.id), values.take)
  const framed = useFramed()
  const send = (name: string, detail: Parameters<Session['emit']>[2]) => {
    if (node.events.includes(name)) void session.emit(node.id, name, detail)
  }
  const wiring = {
    values,
    texts,
    command: (id: string, value?: string) => send('command', value === undefined ? { id } : { id, value }),
    preview: (id: string, value: string | null) => framed(id, () => send('preview', { id, value })),
    picture: (file: string) => fileAddress(session.pageFiles(), file),
  }
  return <Ribbon wiring={wiring} label={node.props.label} tabs={node.props.tabs} file={node.props.file} onFile={() => send('file', null)} onTab={(id) => send('tab', id)} />
}
