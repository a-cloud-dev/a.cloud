import { useState } from 'react'
import { CaseSensitiveIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { ToolbarButton } from '../../kit'
import { setLink } from '../commands/marks'
import { FormatBar } from '../editor/FormatBar'
import type { TextEngine } from '../engine/TextEngine'
import { FieldTools } from './FieldTools'

export function MarkedTools({ engine, fills }: { engine: TextEngine; fills: boolean }) {
  const t = useT()
  const [open, setOpen] = useState<'tools' | 'link' | null>(null)
  const link = () => {
    if (engine.getToolbar().link === null) setOpen('link')
    else engine.exec(setLink(null))
  }
  return (
    <>
      <span className="absolute top-0.5 right-1">
        <ToolbarButton icon={CaseSensitiveIcon} label={t('rt.toolbar')} pressed={open === 'tools'} onClick={() => setOpen(open === 'tools' ? null : 'tools')} />
      </span>
      {open ? <FieldTools key={open} engine={engine} history={false} fills={fills} tools="below" asksFirst={open === 'link'} onLinked={open === 'link' ? () => setOpen(null) : undefined} /> : <FormatBar engine={engine} editable onLink={link} />}
    </>
  )
}
