import { InboxIcon } from 'lucide-react'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { Empty } from '@/ui/Empty'
import { ProgressBar } from '@/ui/ProgressBar'
import { Skeleton } from '@/ui/Skeleton'
import { ConfirmDemo } from '../InPlaceDemos'
import { Cell, Group, Wide } from './Cell'

export function Feedback() {
  return (
    <Group title="Feedback">
      <Cell title="Callouts">
        <Wide><Callout title="Backups run every night">The last one finished at 3:12.</Callout></Wide>
        <Wide><Callout tone="warning" title="There is no backup yet" action={<Button variant="outlined" compact>Set up</Button>}>Choose where copies are kept.</Callout></Wide>
        <Wide><Callout tone="danger" title="The disk is almost full">Uploads stop at 100 %.</Callout></Wide>
      </Cell>
      <Cell title="Question in place">
        <Wide><ConfirmDemo /></Wide>
      </Cell>
      <Cell title="Empty state">
        <Wide><Empty layout="note" icon={InboxIcon} title="No messages yet" body="New mail shows up here." action={<Button variant="filled" compact>Compose</Button>} /></Wide>
      </Cell>
      <Cell title="Progress">
        <Wide><ProgressBar label="Upload" value={0.6} /></Wide>
        <Wide><ProgressBar label="Failed" value={0.3} tone="error" /></Wide>
        <Wide><ProgressBar label="Storage" value={0.8} tone="meter" /></Wide>
        <Wide><ProgressBar label="Quota" value={0.45} tone="meter" /></Wide>
      </Cell>
      <Cell title="Loading">
        <Wide><Skeleton rows={3} /></Wide>
      </Cell>
    </Group>
  )
}
