import { HotkeyHelp } from '@/ui/HotkeyHelp'
import { sends, type PartProps } from './part.ts'

export const RemoteKeyHelp = ({ session, node }: PartProps<'KeyHelp'>) => (node.props.open ? <HotkeyHelp onClose={() => sends(session, node)('close')?.()} /> : null)
