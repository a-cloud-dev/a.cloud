import { TriangleAlertIcon } from 'lucide-react'
import { Icon } from './Icon'

export function WarningSign() {
  return (
    <span data-slot="warning-sign" className="inline-flex shrink-0 text-signal-amber">
      <Icon icon={TriangleAlertIcon} size={16} />
    </span>
  )
}
