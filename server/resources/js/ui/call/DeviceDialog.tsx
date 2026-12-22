import { Button } from '../Button'
import { Dialog, DialogActions } from '../Dialog'
import { useMediaPreview, type DeviceChoice } from '../hooks/useMediaPreview'
import { DevicePickers } from './DevicePickers'
import type { CallLabels } from './types'

type Props = { open: boolean; choice: DeviceChoice; onChange: (next: DeviceChoice) => void; onClose: () => void; labels: CallLabels }

export function DeviceDialog({ open, choice, onChange, onClose, labels }: Props) {
  const { devices } = useMediaPreview({ ...choice, micOn: false, camOn: false }, labels.devices.unnamed)
  return (
    <Dialog open={open} onOpenChange={(next) => (next ? undefined : onClose())} title={labels.settingsTitle} closeLabel={labels.close} width={520}>
      <DevicePickers devices={devices} choice={choice} onChange={onChange} labels={labels.devices} />
      <DialogActions>
        <Button variant="text" onClick={onClose}>
          {labels.settingsDone}
        </Button>
      </DialogActions>
    </Dialog>
  )
}
