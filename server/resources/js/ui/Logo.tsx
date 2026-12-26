export function LogoMark({ size = 32, src = '/favicon.svg?v=3' }: { size?: number; src?: string }) {
  return <img src={src} width={size} height={size} alt="" className="object-contain" />
}
