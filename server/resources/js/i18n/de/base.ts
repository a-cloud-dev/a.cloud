import type { en as english } from '../en/base'
import { deApps } from './apps'
import { deCore } from './core'
import { deSchedule } from './schedule'
import { deFiles } from './files'
import { deIdentity } from './identity'
import { deKit } from './kit'
import { deReading } from './reading'
import { deRichtext } from './richtext'
import { deShell } from './shell'
import { deTalk } from './talk'
import { deEverywhere } from './everywhere'

export const de: Record<keyof typeof english, string> = {
  ...deRichtext,
  ...deCore,
  ...deKit,
  ...deReading,
  ...deSchedule,
  ...deFiles,
  ...deApps,
  ...deIdentity,
  ...deEverywhere,
  ...deShell,
  ...deTalk,
}
