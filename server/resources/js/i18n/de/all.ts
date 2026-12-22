import type { MessageKey } from '../messages'
import { deRichtext } from './richtext'
import { deAccount } from './account'
import { deAdmin } from './admin'
import { deAdminEngine } from './adminEngine'
import { deAdminPlatform } from './adminPlatform'
import { deApps } from './apps'
import { deCore } from './core'
import { deEditor } from './editor'
import { deFiles } from './files'
import { deIdentity } from './identity'
import { deOffice } from './office'
import { deStore } from './store'
import { deSheets } from './sheets'
import { deShell } from './shell'

export const de: Record<MessageKey, string> = {
  ...deRichtext,
  ...deCore,
  ...deFiles,
  ...deApps,
  ...deIdentity,
  ...deOffice,
  ...deSheets,
  ...deStore,
  ...deShell,
  ...deAdmin,
  ...deAdminEngine,
  ...deAdminPlatform,
  ...deAccount,
  ...deEditor,
}
