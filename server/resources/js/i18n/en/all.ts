import { enAccount } from './account'
import { enAdmin } from './admin'
import { enAdminEngine } from './adminEngine'
import { enAdminPlatform } from './adminPlatform'
import { enApps } from './apps'
import { enCore } from './core'
import { enEditor } from './editor'
import { enFiles } from './files'
import { enIdentity } from './identity'
import { enOffice } from './office'
import { enStore } from './store'
import { enSheets } from './sheets'
import { enShell } from './shell'

export const en = {
  ...enCore,
  ...enFiles,
  ...enApps,
  ...enIdentity,
  ...enOffice,
  ...enSheets,
  ...enStore,
  ...enShell,
  ...enAdmin,
  ...enAdminEngine,
  ...enAdminPlatform,
  ...enAccount,
  ...enEditor,
}
