import { enApps } from './apps'
import { enCore } from './core'
import { enSchedule } from './schedule'
import { enFiles } from './files'
import { enIdentity } from './identity'
import { enKit } from './kit'
import { enReading } from './reading'
import { enRichtext } from './richtext'
import { enShell } from './shell'
import { enTalk } from './talk'
import { enEverywhere } from './everywhere'

export const en = {
  ...enRichtext,
  ...enCore,
  ...enKit,
  ...enReading,
  ...enSchedule,
  ...enFiles,
  ...enApps,
  ...enIdentity,
  ...enEverywhere,
  ...enShell,
  ...enTalk,
}
