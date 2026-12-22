import type { MessageKey } from '../messages'
import { deAccount } from './account'
import { deAdmin } from './admin'
import { deAdminEngine } from './adminEngine'
import { deAdminPlatform } from './adminPlatform'
import { deApps } from './apps'
import { deConnect } from './connect'
import { deCore } from './core'
import { deEditor } from './editor'
import { deFiles } from './files'
import { deIdentity } from './identity'
import { deOffice } from './office'
import { deRichtext } from './richtext'
import { deStore } from './store'
import { deSheets } from './sheets'
import { deShell } from './shell'
import { deWiki } from './wiki'

export const de: Record<MessageKey, string> = {
  ...deCore,
  ...deFiles,
  ...deApps,
  ...deIdentity,
  ...deOffice,
  ...deSheets,
  ...deStore,
  ...deRichtext,
  ...deWiki,
  ...deShell,
  ...deConnect,
  ...deAdmin,
  ...deAdminEngine,
  ...deAdminPlatform,
  ...deAccount,
  ...deEditor,
}
