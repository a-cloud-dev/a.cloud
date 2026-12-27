import { useState } from 'react'
import { router } from '@inertiajs/react'
import { ExternalLinkIcon } from 'lucide-react'
import type { AiActionCard, AiBlock, AiBlockActionResponse, AiEntityCard } from '@/types/api'
import { call } from '@/http/client'
import { useT } from '@/i18n'
import { Frame } from '@/ui/Box'
import { Button } from '@/ui/Button'
import { Properties, Property, StatusChip } from '@/ui/kit'
import { notify } from '@/ui/dom/snackbar'
import { AiVisualBlockView } from './AiVisualBlockView'

function toneOf(raw: string | null | undefined): 'success' | 'error' | 'warning' | 'neutral' {
  if (raw === 'success' || raw === 'error' || raw === 'warning') return raw
  return 'neutral'
}

function EntityCardView({ card }: { card: AiEntityCard }) {
  const t = useT()
  const [busyId, setBusyId] = useState<string | null>(null)

  const runAction = async (id: string, action: string, payload: unknown) => {
    setBusyId(id)
    try {
      const response = await call<AiBlockActionResponse>('post', '/ai/block/action', {
        action,
        blockKind: 'entity',
        payload,
      })
      notify(t('shell.ai.savedAs', { name: response.savedAs }))
      router.visit(response.href)
    } catch {
      notify(t('shell.ai.failed'))
    } finally {
      setBusyId(null)
    }
  }

  return (
    <Frame tone="card" className="flex flex-col gap-2 p-2.5">
      <div className="flex items-start justify-between gap-2">
        <div className="min-w-0">
          <p className="truncate text-xs font-semibold text-foreground">{card.title}</p>
          {card.subtitle ? <p className="truncate text-xs text-muted-foreground">{card.subtitle}</p> : null}
        </div>
        {card.status ? <StatusChip tone={toneOf(card.tone)} label={card.status} /> : null}
      </div>
      {card.meta.length > 0 ? (
        <Properties>
          {card.meta.map((pair, idx) => (
            <Property key={idx} label={pair.label}>
              {pair.value}
            </Property>
          ))}
        </Properties>
      ) : null}
      {card.href || card.actions.length > 0 ? (
        <div className="flex flex-wrap items-center gap-1.5">
          {card.href ? (
            <Button variant="outlined" compact icon={ExternalLinkIcon} onClick={() => router.visit(card.href ?? '/home')}>
              {t('shell.ai.openItem')}
            </Button>
          ) : null}
          {card.actions.map((act) => (
            <Button
              key={act.id}
              variant={act.primary ? 'filled' : 'outlined'}
              compact
              disabled={busyId === act.id}
              onClick={() => void runAction(act.id, act.action, act.payload)}
            >
              {act.label}
            </Button>
          ))}
        </div>
      ) : null}
    </Frame>
  )
}

function ActionPreviewView({ card }: { card: AiActionCard }) {
  return (
    <Frame tone="muted" className="flex flex-col gap-1.5 p-2.5">
      <span className="text-xs font-semibold text-foreground">{card.title}</span>
      {card.fields.length > 0 ? (
        <Properties>
          {card.fields.map((pair, idx) => (
            <Property key={idx} label={pair.label}>
              {pair.value}
            </Property>
          ))}
        </Properties>
      ) : (
        <span className="text-xs text-muted-foreground">{card.summary}</span>
      )}
    </Frame>
  )
}

export function AiBlockView({ block }: { block: AiBlock }) {
  switch (block.kind) {
    case 'entity':
      return <EntityCardView card={block} />
    case 'visual':
      return <AiVisualBlockView block={block} />
    case 'action_preview':
      return <ActionPreviewView card={block} />
  }
}
