import { deCall } from './call'
import type { MessageKey } from '../messages'
import { deRichtext } from './richtext'
import { deAccount } from './account'
import { deAdmin } from './admin'
import { deAdminEngine } from './adminEngine'
import { deAdminPlatform } from './adminPlatform'
import { deApps } from './apps'
import { deCore } from './core'
import { deFiles } from './files'
import { deIdentity } from './identity'
import { deStore } from './store'
import { deShell } from './shell'

export const de: Record<MessageKey, string> = {
  ...deRichtext,
  ...deCore,
  ...deCall,
  ...deFiles,
  ...deApps,
  ...deIdentity,
  ...deStore,
  ...deShell,
  ...deAdmin,
  ...deAdminEngine,
  ...deAdminPlatform,
  ...deAccount,
}
