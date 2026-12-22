import { useT } from '@/i18n'
import { RadioList } from '@/ui/RadioList'

export type Cutover = 'drain' | 'revoke'

export function CutoverChoice({ value, onChange }: { value: Cutover; onChange: (value: Cutover) => void }) {
  const t = useT()
  return (
    <RadioList<Cutover>
      label={t('admin.engine.cutover.label')}
      value={value}
      onChange={onChange}
      options={[
        { id: 'drain', label: t('admin.engine.cutover.drain') },
        { id: 'revoke', label: t('admin.engine.cutover.revoke') },
      ]}
    />
  )
}
