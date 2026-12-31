import { loadTexts } from '@/i18n'
import { ensureTemporal } from '@/ui/schedule/temporal'
import { lazyView } from '@/ui/lazyView'
import { CalendarPlace } from './calendarPlace.tsx'
import { AttachmentsPlace } from './attachmentsPlace.tsx'
import { RichTextPlace } from './richTextPlace.tsx'

const room = (height: string) => <div className={`${height} w-full`} />

export const RemoteChart = lazyView(() => import('./chart.tsx').then((module) => module.default), room('h-60'))
export const RemoteTimeline = lazyView(() => Promise.all([import('./timeline.tsx'), loadTexts(['drawings'])]).then(([module]) => module.default), room('h-60'))
export const RemoteGraph = lazyView(() => Promise.all([import('./graph.tsx'), loadTexts(['drawings'])]).then(([module]) => module.default), room('h-80'))
export const RemoteAccess = lazyView(() => import('./access.tsx').then((module) => module.default), room('h-32'))
export const RemoteReactions = lazyView(() => import('./reactions.tsx').then((module) => module.default), room('h-control'))
export const RemoteAttachments = lazyView(() => import('./attachments.tsx').then((module) => module.default), AttachmentsPlace)
export const RemoteDiff = lazyView(() => import('./diff.tsx').then((module) => module.RemoteDiff), room('h-6'))
export const RemoteMonthPicker = lazyView(() => import('./monthPicker.tsx').then((module) => module.default), room('h-60'))
export const RemoteCalendar = lazyView(() => Promise.all([import('./calendar.tsx'), ensureTemporal()]).then(([module]) => module.default), <CalendarPlace />)
export const RemotePrint = lazyView(() => Promise.all([import('./print.tsx'), ensureTemporal()]).then(([module]) => module.default), null)
export const PickedFiles = lazyView(() => import('./pickedFiles.tsx').then((module) => module.default), null)
export const StandingStill = lazyView(() => import('./standingStill.tsx').then((module) => module.default), null)
export const RichTextPart = lazyView(() => Promise.all([import('./richtext.tsx'), loadTexts(['richtext'])]).then(([module]) => module.default), RichTextPlace)
