const OUTLINE = 'M120-200V-760H840V-200ZM180-260H780V-700H180ZM180-540H780V-480H180Z'
const HEADER = 'M180-700H780V-540H180Z'

export function HeaderRowIcon() {
  return (
    <svg viewBox="0 -960 960 960" width={18} height={18} fill="currentColor" aria-hidden="true" focusable="false" className="flex-none">
      <path d={OUTLINE} />
      <path d={HEADER} opacity={0.4} />
    </svg>
  )
}
