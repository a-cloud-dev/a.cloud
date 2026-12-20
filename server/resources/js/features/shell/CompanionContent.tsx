import { Suspense } from 'react'
import { Link, usePage } from '@inertiajs/react'
import { BookOpenIcon, CalendarPlusIcon, CheckCircle2Icon, MailIcon, PlusIcon, Trash2Icon, VideoIcon, XIcon } from 'lucide-react'
import type { CompanionView, HomeEvent, HomeIssue } from '@/types/api'
import { AiPanel } from '@/features/ai/light'
import { startIn } from '@/features/connect/light'
import { call } from '@/http/client'
import { isActiveHref } from '@/http/href'
import { useLocale, useT } from '@/i18n'
import { AutoTextarea } from '@/ui/AutoTextarea'
import { Button, IconButton } from '@/ui/Button'
import { Drawer } from '@/ui/Drawer'
import { ResizablePane } from '@/ui/ResizablePane'
import { PanelTabs } from '@/ui/PanelTabs'
import { Skeleton } from '@/ui/Skeleton'
import { useAsyncResult } from '@/ui/hooks/useAsyncResult'
import { useIsTablet } from '@/ui/hooks/useMediaQuery'
import { setCompanionTab, useCompanionNote, writeCompanionNote, type CompanionTab } from './companionState'

const timeFormats = new Map<string, Intl.DateTimeFormat>()

function eventTime(event: HomeEvent, locale: string, allDay: string): string {
  if (event.allDay) return allDay
  let fmt = timeFormats.get(locale)
  if (!fmt) {
    fmt = new Intl.DateTimeFormat(locale, { hour: '2-digit', minute: '2-digit' })
    timeFormats.set(locale, fmt)
  }
  return `${fmt.format(event.startMs)} – ${fmt.format(event.endMs)}`
}

function TodayPanel({ events, loading }: { events: CompanionView['events'] | undefined; loading: boolean }) {
  const t = useT()
  const locale = useLocale()
  const items = (events?.items ?? []).filter((item) => !item.finished)
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="scroll-thin flex-1 overflow-y-auto p-3">
        {loading ? (
          <Skeleton rows={4} />
        ) : items.length === 0 ? (
          <p className="py-6 text-center text-sm text-muted-foreground">{t('shell.companion.noEvents')}</p>
        ) : (
          <ul className="grid gap-2">
            {items.map((event) => (
              <li key={event.id} className="flex flex-col gap-1.5 rounded-md bg-background p-2.5 ring-1 ring-border">
                <div className="flex items-start gap-2">
                  <span aria-hidden className="mt-1.5 size-2 shrink-0 rounded-full" style={{ backgroundColor: event.color || 'var(--color-primary)' }} />
                  <div className="min-w-0 flex-1">
                    <p className="truncate text-sm font-medium">{event.title}</p>
                    <p className="text-xs text-muted-foreground tabular-nums">{eventTime(event, locale, t('shell.companion.allDay'))}</p>
                    {event.location ? <p className="truncate text-xs text-subtle">{event.location}</p> : null}
                  </div>
                </div>
                {event.joinUrl && isActiveHref(event.joinUrl) ? (
                  <div className="flex justify-end">
                    <Button variant="filled" compact icon={VideoIcon} href={event.joinUrl}>
                      {t('shell.companion.join')}
                    </Button>
                  </div>
                ) : null}
              </li>
            ))}
          </ul>
        )}
      </div>
      <div className="flex items-center justify-between border-t border-border px-3 py-2">
        <Link href="/calendar" className="text-xs text-primary hover:underline">
          {t('shell.companion.openCalendar')}
        </Link>
        <Button variant="quiet" compact icon={CalendarPlusIcon} onClick={() => startIn('calendar', {})}>
          {t('shell.companion.newEvent')}
        </Button>
      </div>
    </div>
  )
}

function TasksPanel({ issues, loading }: { issues: readonly HomeIssue[]; loading: boolean }) {
  const t = useT()
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="scroll-thin flex-1 overflow-y-auto p-3">
        {loading ? (
          <Skeleton rows={4} />
        ) : issues.length === 0 ? (
          <div className="flex flex-col items-center gap-2 py-8 text-center text-muted-foreground">
            <CheckCircle2Icon className="size-6 opacity-50" />
            <p className="text-sm">{t('shell.companion.noTasks')}</p>
          </div>
        ) : (
          <ul className="grid gap-1.5">
            {issues.map((issue) => (
              <li key={issue.key}>
                <Link
                  href={`/projects/${encodeURIComponent(issue.projectKey)}/issues/${encodeURIComponent(issue.key)}`}
                  className="flex flex-col gap-0.5 rounded-md bg-background p-2.5 text-foreground no-underline ring-1 ring-border transition-colors hover:bg-accent"
                >
                  <div className="flex items-center justify-between gap-2">
                    <span className="font-mono text-xs text-muted-foreground">{issue.key}</span>
                    {issue.dueDate ? <span className="text-xs text-subtle tabular-nums">{issue.dueDate}</span> : null}
                  </div>
                  <span className="line-clamp-2 text-sm font-medium">{issue.summary}</span>
                </Link>
              </li>
            ))}
          </ul>
        )}
      </div>
      <div className="flex items-center justify-between border-t border-border px-3 py-2">
        <Link href="/projects" className="text-xs text-primary hover:underline">
          {t('shell.companion.openProjects')}
        </Link>
        <Button variant="quiet" compact icon={PlusIcon} onClick={() => startIn('projects', {})}>
          {t('shell.companion.newTask')}
        </Button>
      </div>
    </div>
  )
}

function NotesPanel({ userId, wikiEnabled }: { userId: number; wikiEnabled: boolean }) {
  const t = useT()
  const note = useCompanionNote(userId)
  const trimmed = note.trim()
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex min-h-0 flex-1 flex-col p-3">
        <div className="flex min-h-0 flex-1 flex-col rounded-md bg-background ring-1 ring-border">
          <AutoTextarea
            value={note}
            onChange={(event) => writeCompanionNote(userId, event.target.value)}
            placeholder={t('shell.companion.notePlaceholder')}
            aria-label={t('shell.companion.notes')}
            rows={10}
            className="min-h-48 max-h-none flex-1 p-3 text-sm leading-relaxed"
          />
          <div className="flex items-center justify-between border-t border-border px-2.5 py-1.5 text-xs text-subtle">
            <span>{t('shell.companion.savedLocal')}</span>
            {trimmed !== '' ? (
              <IconButton icon={Trash2Icon} label={t('shell.companion.noteClear')} small onClick={() => writeCompanionNote(userId, '')} />
            ) : null}
          </div>
        </div>
      </div>
      <div className="flex flex-wrap items-center justify-end gap-1.5 border-t border-border px-3 py-2">
        <Button variant="quiet" compact icon={MailIcon} disabled={trimmed === ''} onClick={() => startIn('mail', { text: trimmed })}>
          {t('shell.companion.noteToMail')}
        </Button>
        {wikiEnabled ? (
          <Button variant="quiet" compact icon={BookOpenIcon} disabled={trimmed === ''} onClick={() => startIn('wiki', { text: trimmed })}>
            {t('shell.companion.noteToWiki')}
          </Button>
        ) : null}
      </div>
    </div>
  )
}

function CompanionBody({ tab, userId, aiEnabled }: { tab: CompanionTab; userId: number; aiEnabled: boolean }) {
  const t = useT()
  const disabledApps = usePage().props.instance?.disabledApps ?? []
  const projectsEnabled = !disabledApps.includes('projects')
  const wikiEnabled = !disabledApps.includes('wiki')
  const activeTab: CompanionTab = (tab === 'ai' && !aiEnabled) || (tab === 'tasks' && !projectsEnabled) ? 'today' : tab
  const data = useAsyncResult<CompanionView | null>(
    activeTab === 'notes' || activeTab === 'ai' ? null : 'companion',
    (_, signal) => call<CompanionView>('get', '/companion', undefined, signal),
    null,
    0,
  )
  const tabs = [
    ...(aiEnabled ? [{ id: 'ai', label: t('shell.ai.tab') }] : []),
    { id: 'today', label: t('shell.companion.today') },
    ...(projectsEnabled ? [{ id: 'tasks', label: t('shell.companion.tasks') }] : []),
    { id: 'notes', label: t('shell.companion.notes') },
  ]
  const loading = activeTab !== 'notes' && activeTab !== 'ai' && data === null
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex h-11 shrink-0 items-center justify-between border-b border-border px-3">
        <span className="text-sm font-semibold">{activeTab === 'ai' ? t('shell.ai.title') : t('shell.companion.title')}</span>
        <IconButton icon={XIcon} label={t('common.close')} small onClick={() => setCompanionTab(null)} />
      </div>
      <PanelTabs
        value={activeTab}
        tabs={tabs}
        label={t('shell.companion.title')}
        onChange={(next) => {
          if (next === 'ai' || next === 'today' || next === 'tasks' || next === 'notes') setCompanionTab(next)
        }}
      />
      {activeTab === 'ai' ? (
        <Suspense fallback={<div className="p-3"><Skeleton rows={4} /></div>}>
          <AiPanel />
        </Suspense>
      ) : null}
      {activeTab === 'today' ? <TodayPanel events={data?.events} loading={loading} /> : null}
      {activeTab === 'tasks' ? <TasksPanel issues={data?.issues ?? []} loading={loading} /> : null}
      {activeTab === 'notes' ? <NotesPanel userId={userId} wikiEnabled={wikiEnabled} /> : null}
    </div>
  )
}

export function CompanionContent({ tab, userId, aiEnabled }: { tab: CompanionTab; userId: number; aiEnabled: boolean }) {
  const t = useT()
  const tablet = useIsTablet()
  if (tablet) {
    return (
      <Drawer open side="right" title={t('shell.companion.title')} className="p-0 pb-0" onOpenChange={(open) => !open && setCompanionTab(null)}>
        <CompanionBody tab={tab} userId={userId} aiEnabled={aiEnabled} />
      </Drawer>
    )
  }
  return (
    <ResizablePane
      storageKey="companion"
      side="right"
      defaultWidth={336}
      minWidth={280}
      maxWidth={560}
      aria-label={t('shell.companion.title')}
      data-testid="companion-rail"
      className="border-l border-border bg-sidebar"
    >
      <CompanionBody tab={tab} userId={userId} aiEnabled={aiEnabled} />
    </ResizablePane>
  )
}
