import { enAccount } from './account'
import { enAdmin } from './admin'
import { enAdminEngine } from './adminEngine'
import { enAdminPlatform } from './adminPlatform'
import { enApps } from './apps'
import { enConnect } from './connect'
import { enCore } from './core'
import { enEditor } from './editor'
import { enFiles } from './files'
import { enIdentity } from './identity'
import { enOffice } from './office'
import { enRichtext } from './richtext'
import { enStore } from './store'
import { enSheets } from './sheets'
import { enShell } from './shell'
import { enWiki } from './wiki'

export const en = {
  ...enCore,
  ...enFiles,
  ...enApps,
  ...enIdentity,
  ...enOffice,
  ...enSheets,
  ...enStore,
  ...enRichtext,
  ...enWiki,
  ...enShell,
  ...enConnect,
  ...enAdmin,
  ...enAdminEngine,
  ...enAdminPlatform,
  ...enAccount,
  ...enEditor,
}
