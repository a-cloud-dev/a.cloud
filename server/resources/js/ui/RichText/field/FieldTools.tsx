import { useState } from 'react'
import { LinkIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { NameField } from '../../NameField'
import { setLink } from '../commands/marks'
import type { TextEngine } from '../engine/TextEngine'
import { ToolsFrame, type Room } from '../ToolsFrame'
import { CompactToolbar } from './CompactToolbar'

type Props = Room & { engine: TextEngine; history?: boolean; asksFirst?: boolean; onLinked?: () => void }

export function FieldTools({ engine, history = true, asksFirst = false, onLinked, ...room }: Props) {
  const t = useT()
  const [linking, setLinking] = useState(false)
  const isAsking = linking || asksFirst
  const leave = () => {
    setLinking(false)
    engine.focus()
    onLinked?.()
  }
  const link = (href: string | null) => {
    engine.exec(setLink(href))
    leave()
  }
  return (
    <ToolsFrame {...room}>
      <CompactToolbar engine={engine} history={history} onLink={() => (engine.getToolbar().link === null ? setLinking(true) : link(null))} />
      {isAsking ? (
        <div className="flex border-t border-border px-2 py-1">
          <NameField icon={LinkIcon} label={t('rt.link.url')} initial="https://" selectTo={0} onSave={link} onCancel={leave} />
        </div>
      ) : null}
    </ToolsFrame>
  )
}
