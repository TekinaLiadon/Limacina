import { inject, provide, ref, type InjectionKey } from 'vue'
import type { ViewerControls } from '@/06-shared'

const VIEWER_CONTROLS_KEY: InjectionKey<ViewerControls> = Symbol('viewer-controls')

const ROTATE_STEP = 45
const ELEVATION_STEP = 15
export const ELEVATION_MIN = -22.5
export const ELEVATION_MAX = 45
const DEFAULT_ELEVATION = 13
const ZOOM_STEP_FACTOR = 1.25
export const MIN_ZOOM_PERCENT = 10
export const DEFAULT_VIEWER_MIN_ZOOM = 5
const FULL_TURN = 360
const DEFAULT_FIT_DISTANCE = 22

export function zoomPercent(fitDistance: number, zoomLevel: number): number {
  return Math.max(MIN_ZOOM_PERCENT, Math.round((fitDistance / zoomLevel) * 100))
}

function stepZoomIn(minZoom: number, zoomLevel: number): number {
  return Math.max(minZoom, zoomLevel / ZOOM_STEP_FACTOR)
}

function stepZoomOut(fitDistance: number, zoomLevel: number): number {
  const maxDistance = fitDistance * (100 / MIN_ZOOM_PERCENT)
  return Math.min(maxDistance, zoomLevel * ZOOM_STEP_FACTOR)
}

function clampElevation(elevation: number): number {
  return Math.min(ELEVATION_MAX, Math.max(ELEVATION_MIN, elevation))
}

function normalizeYaw(yaw: number): number {
  return ((yaw % FULL_TURN) + FULL_TURN) % FULL_TURN
}

function createViewerControls(getMinZoom: () => number, defaultYaw: number = 0): ViewerControls {
  const zoomLevel = ref<number>(DEFAULT_FIT_DISTANCE)
  const rotationY = ref<number>(defaultYaw)
  const rotationX = ref<number>(DEFAULT_ELEVATION)
  const autoRotate = ref<boolean>(false)
  const fitDistance = ref<number>(DEFAULT_FIT_DISTANCE)

  return {
    get minZoom(): number {
      return getMinZoom()
    },
    zoomLevel,
    rotationY,
    rotationX,
    autoRotate,
    fitDistance,
    zoomIn: (): void => {
      zoomLevel.value = stepZoomIn(getMinZoom(), zoomLevel.value)
    },
    zoomOut: (): void => {
      zoomLevel.value = stepZoomOut(fitDistance.value, zoomLevel.value)
    },
    rotateLeft: (): void => {
      rotationY.value = normalizeYaw(rotationY.value - ROTATE_STEP)
    },
    rotateRight: (): void => {
      rotationY.value = normalizeYaw(rotationY.value + ROTATE_STEP)
    },
    rotateUp: (): void => {
      rotationX.value = clampElevation(rotationX.value + ELEVATION_STEP)
    },
    rotateDown: (): void => {
      rotationX.value = clampElevation(rotationX.value - ELEVATION_STEP)
    },
    resetZoom: (): void => {
      zoomLevel.value = fitDistance.value
    },
    resetView: (): void => {
      zoomLevel.value = fitDistance.value
      rotationY.value = defaultYaw
      rotationX.value = DEFAULT_ELEVATION
    },
  }
}

export function provideViewerControls(getMinZoom: () => number, defaultYaw: number = 0): ViewerControls {
  const controls = createViewerControls(getMinZoom, defaultYaw)
  provide(VIEWER_CONTROLS_KEY, controls)
  return controls
}

export function useViewerControls(): ViewerControls {
  return inject(VIEWER_CONTROLS_KEY, () => createViewerControls(() => DEFAULT_VIEWER_MIN_ZOOM), true)
}
