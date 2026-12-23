import { CopyIcon, LayoutGridIcon, Maximize2Icon, MessageSquareIcon, Minimize2Icon, UserRoundIcon } from 'lucide-react'
import type { LucideIcon } from '../Icon'
import type { CallActionIcon } from './types'

export const ACTION_ICONS: Record<CallActionIcon, LucideIcon> = { chat: MessageSquareIcon, copy: CopyIcon, grid: LayoutGridIcon, speaker: UserRoundIcon, minimize: Minimize2Icon, expand: Maximize2Icon }
