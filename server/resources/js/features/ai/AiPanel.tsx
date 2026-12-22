import { useReducer, type KeyboardEvent } from 'react'
import { usePage } from '@inertiajs/react'
import { CheckIcon, LoaderCircleIcon, RotateCcwIcon, SendIcon, SparklesIcon, TriangleAlertIcon, XIcon } from 'lucide-react'
import type { AiChatResponse, AiConfirmResponse, AiContext, AiPendingAction } from '@/types/api'
import { streamAiChat } from '@/http/aiStream'
import { call } from '@/http/client'
import { useT } from '@/i18n'
import { AutoTextarea } from '@/ui/AutoTextarea'
import { Frame } from '@/ui/Box'
import { Button, IconButton } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { Icon } from '@/ui/Icon'
import { Markdown } from '@/ui/Markdown'
import { AiBlockView } from './AiBlockView'
import { detectAiContext } from './context'
import { aiReducer, INITIAL_AI_STATE, type Entry } from './state'

function suggestionsFor(context: AiContext, t: ReturnType<typeof useT>): string[] {
  if (context.app === 'office' && context.fileKind === 'presentation') {
    return [t('shell.ai.suggest.pptx'), t('shell.ai.suggest.preview'), t('shell.ai.suggest.files')]
  }
  if (context.app === 'office') {
    return [t('shell.ai.suggest.doc'), t('shell.ai.suggest.files')]
  }
  return [t('shell.ai.suggest.files')]
}

function PendingCard({
  action,
  resolved,
  busy,
  onDecide,
}: {
  action: AiPendingAction
  resolved?: { ok: boolean; text: string }
  busy: boolean
  onDecide: (approve: boolean) => void
}) {
  const t = useT()
  return (
    <Frame tone="muted" className="flex flex-col gap-2 p-2.5">
      {action.preview ? (
        <AiBlockView block={action.preview} />
      ) : (
        <div className="flex flex-col gap-0.5">
          <span className="text-xs font-semibold text-foreground">{action.title}</span>
          <span className="text-xs text-muted-foreground">{action.summary}</span>
        </div>
      )}
      {resolved ? (
        <span className="inline-flex items-center gap-1 text-xs font-medium text-muted-foreground">
          <Icon icon={resolved.ok ? CheckIcon : TriangleAlertIcon} size={13} />
          {resolved.text}
        </span>
      ) : (
        <div className="flex items-center gap-1.5">
          <Button variant="filled" compact icon={CheckIcon} disabled={busy} onClick={() => onDecide(true)}>
            {t('shell.ai.approve')}
          </Button>
          <Button variant="outlined" compact icon={XIcon} disabled={busy} onClick={() => onDecide(false)}>
            {t('shell.ai.cancel')}
          </Button>
        </div>
      )}
    </Frame>
  )
}

export function AiPanel() {
  const t = useT()
  const { url, props } = usePage()
  const context = detectAiContext(url, props)
  const [state, dispatch] = useReducer(aiReducer, INITIAL_AI_STATE)

  const submit = async (text: string) => {
    const trimmed = text.trim()
    if (!trimmed || state.busy) return
    const userEntry: Entry = {
      id: `u_${state.entries.length + 1}`,
      role: 'user',
      content: trimmed,
      traces: [],
      pending: [],
      images: [],
      blocks: [],
      resolved: {},
    }
    const assistantId = `a_${state.entries.length + 2}`
    const assistantEntry: Entry = {
      id: assistantId,
      role: 'assistant',
      content: '',
      traces: [],
      pending: [],
      images: [],
      blocks: [],
      resolved: {},
    }
    dispatch({ type: 'send', userEntry, assistantEntry })
    const messages = [...state.entries, userEntry].map((item) => ({ role: item.role, content: item.content }))
    try {
      const streamed = await streamAiChat({ messages, context }, (event) => {
        dispatch({ type: 'streamEvent', entryId: assistantId, event })
      })
      if (!streamed) {
        const response = await call<AiChatResponse>('post', '/ai/chat', { messages, context })
        dispatch({ type: 'reply', entryId: assistantId, response })
      }
    } catch {
      dispatch({ type: 'error', message: t('shell.ai.failed') })
    }
  }

  const decide = async (entryId: string, token: string, approve: boolean) => {
    dispatch({ type: 'confirmStart', token })
    try {
      const result = await call<AiConfirmResponse>('post', '/ai/confirm', { token, approve })
      dispatch({
        type: 'confirmDone',
        entryId,
        token,
        ok: result.ok,
        text: result.summary || (approve ? t('shell.ai.executed') : t('shell.ai.cancelled')),
        images: result.images,
        blocks: result.blocks,
      })
    } catch {
      dispatch({ type: 'error', message: t('shell.ai.failed') })
    }
  }

  const onKeyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    if (event.key === 'Enter' && !event.shiftKey && !event.nativeEvent.isComposing) {
      event.preventDefault()
      void submit(state.draft)
    }
  }

  const contextLabel = context.title ?? context.app
  const suggestions = suggestionsFor(context, t)

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex items-center justify-between gap-2 border-b border-border bg-background/60 px-3 py-1.5">
        <span className="inline-flex min-w-0 items-center gap-1.5 text-xs text-muted-foreground">
          <Icon icon={SparklesIcon} size={13} className="shrink-0 text-primary" />
          <span className="truncate">{t('shell.ai.context', { label: contextLabel })}</span>
        </span>
        {state.entries.length > 0 ? (
          <IconButton icon={RotateCcwIcon} label={t('shell.ai.clear')} small onClick={() => dispatch({ type: 'clear' })} />
        ) : null}
      </div>
      <div className="scroll-thin flex flex-1 flex-col gap-3 overflow-y-auto p-3">
        {state.entries.length === 0 ? (
          <div className="flex flex-col gap-2 pt-2">
            {suggestions.map((prompt) => (
              <Button key={prompt} variant="outlined" compact className="h-auto justify-start py-2 text-left text-xs whitespace-normal" onClick={() => void submit(prompt)}>
                {prompt}
              </Button>
            ))}
          </div>
        ) : null}
        {state.entries.map((entry) => (
          <div key={entry.id} className={entry.role === 'user' ? 'self-end rounded-lg bg-primary px-3 py-2 text-sm text-primary-foreground' : 'flex flex-col gap-2 rounded-lg bg-background p-2.5 text-sm ring-1 ring-border'}>
            {entry.traces.length > 0 ? (
              <div className="flex flex-wrap gap-1">
                {entry.traces.map((trace) => (
                  <span key={trace.id} className="inline-flex items-center gap-1 rounded-sm bg-muted px-1.5 py-0.5 text-xs text-muted-foreground">
                    <Icon icon={trace.ok ? CheckIcon : TriangleAlertIcon} size={11} />
                    {trace.summary}
                  </span>
                ))}
              </div>
            ) : null}
            {entry.role === 'user' ? (
              <p className="whitespace-pre-wrap">{entry.content}</p>
            ) : entry.content ? (
              <div className="prose-sm text-foreground">
                <Markdown text={entry.content} />
              </div>
            ) : null}
            {entry.blocks.length > 0 ? (
              <div className="flex flex-col gap-2">
                {entry.blocks.map((block, idx) => (
                  <AiBlockView key={`${entry.id}_blk_${idx}`} block={block} />
                ))}
              </div>
            ) : null}
            {entry.images.length > 0 ? (
              <div className="grid gap-2">
                {entry.images.map((image, idx) => (
                  <figure key={`${entry.id}_img_${idx}`} className="overflow-hidden rounded-md bg-sidebar ring-1 ring-border">
                    <img src={image.dataUrl} alt={image.label} className="max-h-48 w-full object-contain" />
                    <figcaption className="truncate px-2 py-1 text-xs text-muted-foreground">{image.label}</figcaption>
                  </figure>
                ))}
              </div>
            ) : null}
            {entry.pending.map((action) => (
              <PendingCard
                key={action.token}
                action={action}
                resolved={entry.resolved[action.token]}
                busy={state.confirming === action.token}
                onDecide={(approve) => void decide(entry.id, action.token, approve)}
              />
            ))}
          </div>
        ))}
        {state.busy ? (
          <div className="inline-flex items-center gap-2 text-xs text-muted-foreground">
            <Icon icon={LoaderCircleIcon} size={14} className="animate-spin" />
            {t('shell.ai.thinking')}
          </div>
        ) : null}
        {state.error ? <Callout tone="warning">{state.error}</Callout> : null}
      </div>
      <div className="flex items-end gap-1 border-t border-border bg-background p-2">
        <AutoTextarea
          value={state.draft}
          onChange={(event) => dispatch({ type: 'draft', text: event.target.value })}
          onKeyDown={onKeyDown}
          placeholder={t('shell.ai.placeholder')}
          aria-label={t('shell.ai.title')}
          rows={1}
          disabled={state.busy}
          className="text-sm"
        />
        <IconButton icon={SendIcon} label={t('shell.ai.send')} disabled={state.busy || state.draft.trim() === ''} onClick={() => void submit(state.draft)} />
      </div>
    </div>
  )
}
