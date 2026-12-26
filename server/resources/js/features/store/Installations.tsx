import { usePoll } from '@inertiajs/react'
import type { InstallationView } from '@/types/api'
import { useT, type Translator } from '@/i18n'
import { Callout } from '@/ui/Callout'
import { ProgressBar } from '@/ui/ProgressBar'
import { AppNeeds } from './AppNeeds'

const LOOK_AGAIN_MS = 2000

export function isPreparing(list: readonly InstallationView[], id: string): boolean {
  return list.some((entry) => entry.id === id && entry.state === 'preparing')
}

function words(t: Translator, { name, state, reason }: InstallationView) {
  if (state === 'installed') return { tone: 'success' as const, title: undefined, body: t('store.ready', { name }) }
  if (state === 'changed') return { tone: 'warning' as const, title: undefined, body: reason ?? t('store.askAgain', { name }) }
  return { tone: 'danger' as const, title: t('store.notInstalled', { name }), body: reason ?? t('store.notInstalledLead') }
}

function Entry({ entry, isAbout }: { entry: InstallationView; isAbout: boolean }) {
  const t = useT()
  if (entry.state === 'preparing') {
    const title = t('store.preparing', { name: entry.name })
    return (
      <Callout title={title}>
        <div className="grid gap-2">
          {t('store.preparingLead')}
          <ProgressBar label={title} />
        </div>
      </Callout>
    )
  }
  const { tone, title, body } = words(t, entry)
  return (
    <>
      <Callout tone={tone} title={title}>
        {body}
      </Callout>
      {isAbout ? null : <AppNeeds id={entry.id} name={entry.name} needs={entry.needs} />}
    </>
  )
}

function LookAgain() {
  usePoll(LOOK_AGAIN_MS)
  return null
}

export function Installations({ list, about }: { list: readonly InstallationView[]; about?: string }) {
  const waiting = list.some((entry) => entry.state === 'preparing')
  return (
    <>
      {waiting ? <LookAgain /> : null}
      {list.map((entry) => (
        <Entry key={entry.id} entry={entry} isAbout={entry.id === about} />
      ))}
    </>
  )
}
