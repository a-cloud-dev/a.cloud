import { BoxSelectIcon, LockKeyholeIcon, MoveHorizontalIcon, MoveVerticalIcon, RotateCwIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { Icon } from '@/ui/Icon'
import { PropertyField, PropertySection } from '@/ui/editor/PropertyPanel'
import { InlineInput } from '@/ui/kit'
import type { DesignAction, DesignLayer, RectangleProperties } from './model'

type Props = {
  layer: DesignLayer | undefined
  canRename: boolean
  canTransform: boolean
  onAction: (action: DesignAction) => void
}

const isHex = (value: string) => /^#(?:[\da-f]{6}|[\da-f]{8})$/i.test(value)
const rounded = (n: number) => String(Math.round(n * 100) / 100)

export function DesignInspector({ layer, canRename, canTransform, onAction }: Props) {
  const t = useT()
  if (!layer) return (
    <div className="grid gap-2 p-4 text-sm">
      <Icon icon={BoxSelectIcon} size={20} className="text-muted-foreground" />
      <p className="font-medium">{t('design.workspace.noSelection')}</p>
      <p className="text-muted-foreground">{t('design.workspace.inspectHint')}</p>
    </div>
  )
  const update = (props: RectangleProperties) => onAction({ op: 'rectangle.update', args: { id: layer.id, ...props } })
  const paint = layer.fill ?? ''
  const target = [
    { field: 'x', label: t('design.workspace.x'), symbol: 'X' },
    { field: 'y', label: t('design.workspace.y'), symbol: 'Y' },
    { field: 'width', label: t('design.workspace.width'), icon: MoveHorizontalIcon },
    { field: 'height', label: t('design.workspace.height'), icon: MoveVerticalIcon },
    { field: 'rotation', label: t('design.workspace.rotation'), icon: RotateCwIcon },
  ] as const
  return (
    <div className="min-w-0">
      <PropertySection
        title={t('design.workspace.selection')}
        actions={layer.locked ? <span title={t('design.workspace.locked')}><Icon icon={LockKeyholeIcon} size={14} className="text-muted-foreground" /></span> : null}
      >
        <PropertyField label={t('design.workspace.layerName')}>
          <InlineInput
            key={`${layer.id}:${layer.name}`}
            label={t('design.workspace.layerName')}
            defaultValue={layer.name}
            readOnly={!canRename}
            selectOnFocus
            onKeyDown={(event) => { if (event.key === 'Enter') event.currentTarget.blur() }}
            onBlur={(event) => {
              const input = event.currentTarget
              if (!(input instanceof HTMLInputElement)) return
              const name = input.value.trim()
              if (canRename && name && name !== layer.name) onAction({ op: 'layer.update', args: { id: layer.id, name } })
              else input.value = layer.name
            }}
          />
        </PropertyField>
      </PropertySection>
      <PropertySection title={t('design.workspace.layout')}>
        <div className="grid grid-cols-2 gap-2">
          {target.map(({ field, label, ...symbol }) => (
            <PropertyField key={field} label={label}>
              <InlineInput
                key={`${layer.id}:${layer[field]}`}
                label={label}
                defaultValue={rounded(layer[field])}
                readOnly={!canTransform}
                selectOnFocus
                startIcon={'icon' in symbol ? <Icon icon={symbol.icon} size={14} /> : <span aria-hidden className="text-xs text-muted-foreground">{symbol.symbol}</span>}
                onKeyDown={(event) => { if (event.key === 'Enter') event.currentTarget.blur() }}
                onBlur={(event) => {
                  const input = event.currentTarget
                  if (!(input instanceof HTMLInputElement)) return
                  const raw = input.value.trim()
                  const value = Number(raw.replace(',', '.'))
                  if (canTransform && raw && Number.isFinite(value) && (field !== 'width' && field !== 'height' || value > 0) && value !== layer[field]) update({ [field]: value })
                  else input.value = rounded(layer[field])
                }}
                inputProps={{ inputMode: 'decimal' }}
              />
            </PropertyField>
          ))}
        </div>
      </PropertySection>
      {layer.kind.toLowerCase() === 'rectangle' ? (
        <PropertySection title={t('design.workspace.appearance')}>
          <PropertyField label={t('design.workspace.fill')}>
            <InlineInput
              key={`${layer.id}:${paint}`}
              label={t('design.workspace.fill')}
              defaultValue={paint}
              placeholder={t('design.workspace.fillHint')}
              readOnly={!canTransform}
              selectOnFocus
              startIcon={<svg aria-hidden className="size-4 shrink-0" viewBox="0 0 16 16"><rect x="0.5" y="0.5" width="15" height="15" rx="3" fill={isHex(paint) ? paint : 'transparent'} className="stroke-input" /></svg>}
              onKeyDown={(event) => { if (event.key === 'Enter') event.currentTarget.blur() }}
              onBlur={(event) => {
                const input = event.currentTarget
                if (!(input instanceof HTMLInputElement)) return
                const fill = input.value.trim().toLowerCase()
                if (canTransform && (isHex(fill) || fill === 'none') && fill !== paint.toLowerCase()) update({ fill })
                else input.value = paint
              }}
            />
          </PropertyField>
        </PropertySection>
      ) : null}
    </div>
  )
}
