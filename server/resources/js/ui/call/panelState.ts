export type CallPanel = 'people' | 'settings' | null

export type PanelState = { panel: CallPanel; hadSide: boolean }

export const PANEL_START: PanelState = { panel: null, hadSide: false }

export function followSide(state: PanelState, hasSide: boolean): PanelState {
  if (state.hadSide === hasSide) return state
  return { panel: hasSide && state.panel === 'people' ? null : state.panel, hadSide: hasSide }
}
