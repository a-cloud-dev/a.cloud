import { enCall } from './call'
import { enAccount } from './account'
import { enRichtext } from './richtext'
import { enAdmin } from './admin'
import { enAdminEngine } from './adminEngine'
import { enAdminPlatform } from './adminPlatform'
import { enApps } from './apps'
import { enCore } from './core'
import { enFiles } from './files'
import { enIdentity } from './identity'
import { enStore } from './store'
import { enShell } from './shell'

export const en = {
  ...enRichtext,
  ...enCore,
  ...enCall,
  ...enFiles,
  ...enApps,
  ...enIdentity,
  ...enStore,
  ...enShell,
  ...enAdmin,
  ...enAdminEngine,
  ...enAdminPlatform,
  ...enAccount,
}
