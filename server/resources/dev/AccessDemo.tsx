import { useState } from 'react'
import { AccessDialog, type AccessEntry, type AccessTarget } from '@/ui/AccessDialog'
import { Button } from '@/ui/Button'
import type { Say } from './TreeDemo'

const TEXTS = {
  en: { button: 'Share', title: 'Share “Plan”', viewer: 'Viewer', editor: 'Editor', group: 'Group' },
  de: { button: 'Freigeben', title: '„Plan“ freigeben', viewer: 'Leser', editor: 'Bearbeiter', group: 'Gruppe' },
}

export function AccessDemo({ isGerman, say }: { isGerman: boolean; say: Say }) {
  const language = isGerman ? 'de' : 'en'
  const texts = TEXTS[language]
  const everyone: readonly AccessTarget[] = [
    { key: 'ada', name: 'Ada Example', note: 'ada@example.org', picture: 'person' },
    { key: 'ben', name: 'Ben Example', note: 'ben@example.org', picture: 'person' },
    { key: 'team', name: 'Team', note: texts.group, picture: 'group' },
  ]
  const [entries, setEntries] = useState<readonly AccessEntry[]>(() => everyone.slice(0, 1).map((target) => ({ ...target, role: 'viewer' })))
  const [view, setView] = useState({ isOpen: false, query: '' })
  const matches = everyone.filter((target) => target.name.toLowerCase().includes(view.query.toLowerCase()) && !entries.some((entry) => entry.key === target.key))
  return (
    <>
      <div><Button variant="outlined" onClick={() => setView({ isOpen: true, query: '' })}>{texts.button}</Button></div>
      {view.isOpen ? (
        <AccessDialog
          title={texts.title}
          locale={language}
          state="ready"
          roles={[{ value: 'viewer', label: texts.viewer }, { value: 'editor', label: texts.editor }]}
          owner={{ key: 'me', name: 'Mia Example', picture: 'person' }}
          entries={entries}
          query={view.query}
          matches={view.query ? matches : null}
          onQuery={(query) => setView({ isOpen: true, query })}
          onAdd={(key) => {
            say('add', key)
            setEntries((now) => [...now, ...everyone.filter((target) => target.key === key).map((target) => ({ ...target, role: 'viewer' }))])
            setView({ isOpen: true, query: '' })
          }}
          onRole={(key, role) => {
            say('role', { key, role })
            setEntries((now) => now.map((entry) => (entry.key === key ? { ...entry, role } : entry)))
          }}
          onRemove={(key) => {
            say('remove', key)
            setEntries((now) => now.filter((entry) => entry.key !== key))
          }}
          onClose={() => setView({ isOpen: false, query: '' })}
        />
      ) : null}
    </>
  )
}
