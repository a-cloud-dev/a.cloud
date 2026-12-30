import { late } from '@/ui/dom/late'
import type { PendingFile } from './runner'

export { collectDropped, fromFileList } from './tree'

export const upload = (files: readonly PendingFile[], parentId: number): void => late(() => import('./uploads'), ({ uploads }) => uploads.add(files, parentId))
