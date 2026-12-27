import { useState } from 'react'
import { LinkIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { NameField } from '../../NameField'
import { setLink } from '../commands/marks'
import type { TextEngine } from '../engine/TextEngine'
import { CompactToolbar } from './CompactToolbar'

export function FieldTools({ engine, history = true }: { engine: TextEngine; history?: boolean }) {
  const t = useT()
  const [linking, setLinking] = useState(false)
  const leave = () => {
    setLinking(false)
    engine.focus()
  }
  const link = (href: string | null) => {
    engine.exec(setLink(href))
    leave()
  }
  return (
    <>
      <CompactToolbar engine={engine} history={history} onLink={() => (engine.getToolbar().link === null ? setLinking(true) : link(null))} />
      {linking ? (
        <div className="flex border-b border-border px-2 py-1">
          <NameField icon={LinkIcon} label={t('rt.link.url')} initial="https://" selectTo={0} onSave={link} onCancel={leave} />
        </div>
      ) : null}
    </>
  )
}
