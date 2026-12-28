import { enAccount } from './account'
import { enApps } from './apps'
import { enCore } from './core'
import { enSchedule } from './schedule'
import { enFiles } from './files'
import { enIdentity } from './identity'
import { enKit } from './kit'
import { enRichtext } from './richtext'
import { enShell } from './shell'
import { enTalk } from './talk'
import { enStore } from './store'

export const en = {
  ...enRichtext,
  ...enCore,
  ...enKit,
  ...enSchedule,
  ...enFiles,
  ...enApps,
  ...enIdentity,
  ...enStore,
  ...enShell,
  ...enTalk,
  ...enAccount,
}
