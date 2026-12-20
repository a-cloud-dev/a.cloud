export type CanvasPeer = { id: string | number; name: string; color: string; x: number; y: number }

function peerColor(color: string) {
  return /^#[a-f0-9]{6}$/i.test(color) ? color : '#536fed'
}

export function CanvasPresence({ peers, unit = 1 }: { peers: readonly CanvasPeer[]; unit?: number }) {
  const size = Number.isFinite(unit) ? Math.min(256, Math.max(0.1, unit)) : 1
  return (
    <g aria-hidden="true" pointerEvents="none">
      {peers.filter(({ x, y }) => Number.isFinite(x) && Number.isFinite(y)).map((peer) => {
        const name = peer.name.trim().slice(0, 34)
        const color = peerColor(peer.color)
        return (
          <g key={peer.id} transform={`translate(${peer.x} ${peer.y}) scale(${size})`} data-canvas-peer="">
            <path d="M1 1l14 11-7 .6L5 20Z" fill={color} stroke="white" strokeWidth="1.25" strokeLinejoin="round" />
            {name ? <g transform="translate(12 17)">
              <rect width={Math.min(220, name.length * 7 + 12)} height="17" rx="4" fill={color} />
              <text x="6" y="12" fill="white" className="font-sans" fontSize="10" fontWeight="600">{name}</text>
            </g> : null}
          </g>
        )
      })}
    </g>
  )
}
