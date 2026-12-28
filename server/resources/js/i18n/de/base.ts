import type { en as english } from '../en/base'
import { deAccount } from './account'
import { deApps } from './apps'
import { deCore } from './core'
import { deSchedule } from './schedule'
import { deFiles } from './files'
import { deIdentity } from './identity'
import { deKit } from './kit'
import { deRichtext } from './richtext'
import { deShell } from './shell'
import { deTalk } from './talk'
import { deStore } from './store'

export const de: Record<keyof typeof english, string> = {
  ...deRichtext,
  ...deCore,
  ...deKit,
  ...deSchedule,
  ...deFiles,
  ...deApps,
  ...deIdentity,
  ...deStore,
  ...deShell,
  ...deTalk,
  ...deAccount,
}
