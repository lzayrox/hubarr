import { platform } from '../platform'
import { TizenInputProvider } from './tizen'
import type { InputProvider } from './types'
import { WebInputProvider } from './web'

/** Instantiates the input provider matching the resolved platform target. */
export function createInputProvider(): InputProvider {
  if (platform.target === 'tizen') {
    return new TizenInputProvider()
  }
  return new WebInputProvider()
}

export const inputProvider: InputProvider = createInputProvider()

export {
  findFirstFocusable,
  findNextSpatialCandidate,
  focusFirstInScope,
  getFocusableElements,
  moveSpatialFocus,
  type SpatialDirection,
} from './spatial'
export { TizenInputProvider } from './tizen'
export {
  InputProvider,
  type InputAction,
  type InputHandler,
  type InputProviderCallbacks,
  type InputSource,
  type NormalizedInputEvent,
} from './types'
export { WebInputProvider } from './web'
