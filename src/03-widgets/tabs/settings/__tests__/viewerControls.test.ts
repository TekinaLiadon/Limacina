import { describe, expect, it } from 'vitest'
import { array, assert, check, constantFrom, double, pre, property } from 'fast-check'
import { defineComponent, h } from 'vue'
import { mount } from '@vue/test-utils'
import { provideViewerControls, useViewerControls, zoomPercent } from '../viewerControls'
import type { ViewerControls } from '@/06-shared'

const FIT_DISTANCE = 22
const ZOOM_CEILING = FIT_DISTANCE * 10
const MIN_ZOOM_PERCENT = 10
const ELEVATION_STEP = 15
const ELEVATION_MIN = -22.5
const ELEVATION_MAX = 45
const DEFAULT_ELEVATION = 13
const ROTATE_STEP = 45
const ZOOM_STEP_FACTOR = 1.25
const EPS = 1e-9

type ControlAction =
  | 'zoomIn'
  | 'zoomOut'
  | 'rotateLeft'
  | 'rotateRight'
  | 'rotateUp'
  | 'rotateDown'
  | 'resetZoom'
  | 'resetView'

const createControls = (minZoom = 5, defaultYaw = 0): ViewerControls => {
  let captured: ViewerControls | null = null
  const child = defineComponent({
    setup(): void {
      captured = useViewerControls()
    },
    render: () => h('div'),
  })
  const host = defineComponent({
    setup(): void {
      provideViewerControls(() => minZoom, defaultYaw)
    },
    render: () => h(child),
  })
  const wrapper = mount(host)
  wrapper.unmount()
  if (captured === null) throw new Error('controls were not provided')
  return captured
}

const runActions = (controls: ViewerControls, actions: readonly ControlAction[]): void => {
  for (const action of actions) controls[action]()
}

const withViolation = (controls: ViewerControls, overrides: Partial<ViewerControls>): ViewerControls => ({
  ...controls,
  ...overrides,
})

const expectViewRestored = (controls: ViewerControls, defaultYaw: number): void => {
  controls.resetView()
  expect(controls.zoomLevel.value).toBe(controls.fitDistance.value)
  expect(controls.rotationY.value).toBe(defaultYaw)
  expect(controls.rotationX.value).toBe(DEFAULT_ELEVATION)
}

const expectZoomInsideBounds = (controls: ViewerControls, minZoom: number): void => {
  expect(controls.zoomLevel.value).toBeGreaterThanOrEqual(minZoom - EPS)
  expect(controls.zoomLevel.value).toBeLessThanOrEqual(ZOOM_CEILING + EPS)
}

const expectYawNormalized = (controls: ViewerControls): void => {
  expect(controls.rotationY.value).toBeGreaterThanOrEqual(0)
  expect(controls.rotationY.value).toBeLessThan(360)
}

const expectElevationInsideBounds = (controls: ViewerControls): void => {
  expect(controls.rotationX.value).toBeGreaterThanOrEqual(ELEVATION_MIN)
  expect(controls.rotationX.value).toBeLessThanOrEqual(ELEVATION_MAX)
}

const expectPercentRule = (
  percent: (fitDistance: number, zoomLevel: number) => number,
  fitDistance: number,
  zoomLevel: number,
): void => {
  const value = percent(fitDistance, zoomLevel)
  expect(value).toBeGreaterThanOrEqual(MIN_ZOOM_PERCENT)
  expect(value).toBe(Math.round((fitDistance / zoomLevel) * 100))
}

const MIN_ZOOM = double({ min: 0.5, max: FIT_DISTANCE, noNaN: true })
const DEFAULT_YAW = double({ min: 0, max: 360, maxExcluded: true, noNaN: true })
const ZOOM_LEVEL = double({ min: 5, max: ZOOM_CEILING, noNaN: true })
const ANY_ACTION = constantFrom<ControlAction>(
  'zoomIn',
  'zoomOut',
  'rotateLeft',
  'rotateRight',
  'rotateUp',
  'rotateDown',
  'resetZoom',
  'resetView',
)
const YAW_ACTION = constantFrom<ControlAction>('rotateLeft', 'rotateRight', 'resetView')
const ELEVATION_ACTION = constantFrom<ControlAction>('rotateUp', 'rotateDown', 'resetView')
const PAIRED_ACTION = constantFrom<ControlAction>('zoomIn', 'zoomOut')
const ACTIONS = array(ANY_ACTION, { maxLength: 24 })
const YAW_ACTIONS = array(YAW_ACTION, { maxLength: 24 })
const ELEVATION_ACTIONS = array(ELEVATION_ACTION, { maxLength: 24 })
const PAIRED_ACTIONS = array(PAIRED_ACTION, { maxLength: 16 })

const YAW_EXAMPLES: [number, ControlAction[]][] = [
  [0, ['rotateLeft']],
  [350, ['rotateRight']],
  [180, ['rotateRight', 'rotateLeft', 'resetView']],
]
const ELEVATION_EXAMPLES: [ControlAction[]][] = [
  [['rotateUp', 'rotateUp', 'rotateUp']],
  [['rotateDown', 'rotateDown', 'rotateDown']],
]
const VIEW_EXAMPLES: [number, ControlAction[]][] = [[0, ['zoomIn', 'rotateUp', 'zoomOut']]]
const PAIRED_EXAMPLES: [number, ControlAction[]][] = [[5, ['zoomOut', 'zoomIn']]]
const ZOOM_EXAMPLES: [number, ControlAction[]][] = [
  [5, ['zoomOut', 'zoomOut', 'zoomOut']],
  [5, ['zoomIn', 'zoomIn', 'zoomIn']],
]

const countActions = (actions: readonly ControlAction[], action: ControlAction): number =>
  actions.filter((entry) => entry === action).length

describe('viewerControls: масштаб и сброс (TC-5)', () => {
  it('делит дистанцию при приближении и умножает при отдалении шагом 1.25', () => {
    const controls = createControls(5)
    controls.fitDistance.value = FIT_DISTANCE
    controls.zoomLevel.value = FIT_DISTANCE

    controls.zoomIn()
    controls.zoomIn()
    controls.zoomIn()

    expect(controls.zoomLevel.value).toBeCloseTo(FIT_DISTANCE / ZOOM_STEP_FACTOR ** 3, 10)

    controls.resetZoom()
    controls.zoomOut()

    expect(controls.zoomLevel.value).toBeCloseTo(FIT_DISTANCE * ZOOM_STEP_FACTOR, 10)
  })

  it('показывает процент как округлённое отношение дистанции посадки к текущей', () => {
    const controls = createControls(5)
    controls.fitDistance.value = FIT_DISTANCE
    controls.zoomLevel.value = FIT_DISTANCE

    controls.zoomIn()
    controls.zoomIn()
    controls.zoomIn()

    expect(zoomPercent(controls.fitDistance.value, controls.zoomLevel.value)).toBe(195)

    controls.resetZoom()
    controls.zoomOut()

    expect(zoomPercent(controls.fitDistance.value, controls.zoomLevel.value)).toBe(80)
  })

  it('возвращает дистанцию посадки и процент 100 по сбросу масштаба', () => {
    const controls = createControls(5)
    controls.fitDistance.value = FIT_DISTANCE
    controls.zoomLevel.value = FIT_DISTANCE

    controls.zoomOut()
    controls.zoomOut()
    controls.resetZoom()

    expect(controls.zoomLevel.value).toBe(FIT_DISTANCE)
    expect(zoomPercent(controls.fitDistance.value, controls.zoomLevel.value)).toBe(100)
  })
})

describe('viewerControls: границы масштаба (TC-6)', () => {
  it('упирает отдаление в потолок дистанции посадки × 10', () => {
    const controls = createControls(5)
    controls.fitDistance.value = FIT_DISTANCE
    controls.zoomLevel.value = FIT_DISTANCE

    for (let step = 0; step < 11; step += 1) controls.zoomOut()

    expect(controls.zoomLevel.value).toBeCloseTo(ZOOM_CEILING, 10)

    controls.zoomOut()

    expect(controls.zoomLevel.value).toBeCloseTo(ZOOM_CEILING, 10)
  })

  it('после потолка приближение меняет масштаб обратно', () => {
    const controls = createControls(5)
    controls.fitDistance.value = FIT_DISTANCE
    controls.zoomLevel.value = FIT_DISTANCE

    for (let step = 0; step < 11; step += 1) controls.zoomOut()
    controls.zoomIn()

    expect(controls.zoomLevel.value).toBeCloseTo(176, 10)
  })

  it('упирает приближение в minZoom вьюера', () => {
    const controls = createControls(5)
    controls.fitDistance.value = FIT_DISTANCE
    controls.zoomLevel.value = FIT_DISTANCE

    for (let step = 0; step < 11; step += 1) controls.zoomIn()

    expect(controls.zoomLevel.value).toBeCloseTo(5, 10)

    controls.zoomIn()

    expect(controls.zoomLevel.value).toBe(5)
  })
})

describe('viewerControls: повороты и сброс вида (TC-7)', () => {
  it('начинает скин-вьюер с yaw ноль', () => {
    const controls = createControls(5, 0)

    expect(controls.rotationY.value).toBe(0)

    controls.resetView()

    expect(controls.rotationY.value).toBe(0)
  })

  it('начинает CPM-вьюер с моделью лицом к камере', () => {
    const controls = createControls(5, 180)

    expect(controls.rotationY.value).toBe(180)
  })

  it('возвращает yaw к значению по умолчанию по сбросу вида', () => {
    const controls = createControls(5, 180)

    controls.rotateRight()

    expect(controls.rotationY.value).toBe(225)

    controls.resetView()

    expect(controls.rotationY.value).toBe(180)
  })

  it('шагает поворотом 45 градусов с нормализацией в диапазон [0, 360)', () => {
    const fromLeftEdge = createControls(5, 0)
    fromLeftEdge.rotateLeft()

    expect(fromLeftEdge.rotationY.value).toBe(315)

    const fromRightEdge = createControls(5, 350)
    fromRightEdge.rotateRight()

    expect(fromRightEdge.rotationY.value).toBe(35)
  })

  it('переключает флаг автоповорота', () => {
    const controls = createControls(5)

    expect(controls.autoRotate.value).toBe(false)

    controls.autoRotate.value = true

    expect(controls.autoRotate.value).toBe(true)

    controls.autoRotate.value = false

    expect(controls.autoRotate.value).toBe(false)
  })

  it('возвращает масштаб, yaw по умолчанию и наклон 13 по сбросу вида', () => {
    const controls = createControls(5, 180)

    controls.zoomOut()
    controls.rotateUp()
    controls.rotateRight()
    controls.resetView()

    expect(controls.zoomLevel.value).toBe(FIT_DISTANCE)
    expect(controls.rotationY.value).toBe(180)
    expect(controls.rotationX.value).toBe(DEFAULT_ELEVATION)
    expect(zoomPercent(controls.fitDistance.value, controls.zoomLevel.value)).toBe(100)
  })

  it('зажимает наклон на границах -22.5 и 45', () => {
    const controls = createControls(5)

    controls.rotateUp()

    expect(controls.rotationX.value).toBe(28)

    controls.rotateUp()

    expect(controls.rotationX.value).toBe(43)

    controls.rotateUp()

    expect(controls.rotationX.value).toBe(45)

    controls.rotateUp()

    expect(controls.rotationX.value).toBe(45)

    controls.resetView()
    controls.rotateDown()

    expect(controls.rotationX.value).toBe(-2)

    controls.rotateDown()

    expect(controls.rotationX.value).toBe(-17)

    controls.rotateDown()

    expect(controls.rotationX.value).toBe(-22.5)

    controls.rotateDown()

    expect(controls.rotationX.value).toBe(-22.5)
  })
})

describe('INV-1: после resetView вид равен исходному', () => {
  it('INV-1: сбрасывает масштаб, yaw и наклон при любой истории нажатий', () => {
    assert(
      property(DEFAULT_YAW, ACTIONS, (defaultYaw, actions) => {
        const controls = createControls(5, defaultYaw)

        runActions(controls, actions)
        expectViewRestored(controls, defaultYaw)
      }),
      { numRuns: 100, examples: VIEW_EXAMPLES },
    )
  })

  it('INV-1 краснеет на подсаженном нарушении: resetView не сбрасывает наклон', () => {
    const run = check(
      property(DEFAULT_YAW, ACTIONS, (defaultYaw, actions) => {
        const controls = withViolation(createControls(5, defaultYaw), {
          resetView: (): void => {
            controls.zoomLevel.value = controls.fitDistance.value
            controls.rotationY.value = defaultYaw
          },
        })

        runActions(controls, actions)
        expectViewRestored(controls, defaultYaw)
      }),
      { numRuns: 100, examples: [[0, ['rotateUp']]] },
    )

    expect(run.failed).toBe(true)
  })
})

describe('INV-2: равное число приближений и отдалений возвращает тот же масштаб', () => {
  it('INV-2: сохраняет масштаб при равном числе плюсов и минусов в любом порядке', () => {
    assert(
      property(MIN_ZOOM, PAIRED_ACTIONS, (minZoom, actions) => {
        pre(countActions(actions, 'zoomIn') === countActions(actions, 'zoomOut'))

        const controls = createControls(minZoom)
        controls.zoomLevel.value = FIT_DISTANCE
        const before = controls.zoomLevel.value

        const staysInside = actions.every((action) => {
          controls[action]()
          const zoom = controls.zoomLevel.value
          return zoom > minZoom + EPS && zoom < ZOOM_CEILING - EPS
        })
        pre(staysInside)

        expect(controls.zoomLevel.value).toBeCloseTo(before, 6)
      }),
      { numRuns: 100, examples: PAIRED_EXAMPLES },
    )
  })

  it('INV-2 краснеет на подсаженном нарушении: отдаление округляет до целых', () => {
    const run = check(
      property(MIN_ZOOM, PAIRED_ACTIONS, (minZoom, actions) => {
        pre(countActions(actions, 'zoomIn') === countActions(actions, 'zoomOut'))

        const controls = withViolation(createControls(minZoom), {
          zoomOut: (): void => {
            controls.zoomLevel.value = Math.min(
              ZOOM_CEILING,
              Math.round(controls.zoomLevel.value * ZOOM_STEP_FACTOR),
            )
          },
        })
        controls.zoomLevel.value = FIT_DISTANCE
        const before = controls.zoomLevel.value

        const staysInside = actions.every((action) => {
          controls[action]()
          const zoom = controls.zoomLevel.value
          return zoom > minZoom + EPS && zoom < ZOOM_CEILING - EPS
        })
        pre(staysInside)

        expect(controls.zoomLevel.value).toBeCloseTo(before, 6)
      }),
      { numRuns: 100, examples: PAIRED_EXAMPLES },
    )

    expect(run.failed).toBe(true)
  })
})

describe('INV-3: масштаб всегда в границах minZoom и fitDistance × 10', () => {
  it('INV-3: не выпускает масштаб из границ при любой истории нажатий', () => {
    assert(
      property(MIN_ZOOM, ACTIONS, (minZoom, actions) => {
        const controls = createControls(minZoom)
        controls.zoomLevel.value = FIT_DISTANCE

        runActions(controls, actions)
        expectZoomInsideBounds(controls, minZoom)
      }),
      { numRuns: 100, examples: ZOOM_EXAMPLES },
    )
  })

  it('INV-3 краснеет на подсаженном нарушении: у пола убран Math.max', () => {
    const run = check(
      property(MIN_ZOOM, ACTIONS, (minZoom, actions) => {
        const controls = withViolation(createControls(minZoom), {
          zoomIn: (): void => {
            controls.zoomLevel.value = controls.zoomLevel.value / ZOOM_STEP_FACTOR
          },
        })
        controls.zoomLevel.value = FIT_DISTANCE

        runActions(controls, actions)
        expectZoomInsideBounds(controls, minZoom)
      }),
      {
        numRuns: 100,
        examples: [[5, Array<ControlAction>(11).fill('zoomIn')]],
      },
    )

    expect(run.failed).toBe(true)
  })
})

describe('INV-4: yaw всегда в диапазоне [0, 360)', () => {
  it('INV-4: нормализует yaw при любой истории поворотов', () => {
    assert(
      property(DEFAULT_YAW, YAW_ACTIONS, (defaultYaw, actions) => {
        const controls = createControls(5, defaultYaw)

        runActions(controls, actions)
        expectYawNormalized(controls)
      }),
      { numRuns: 100, examples: YAW_EXAMPLES },
    )
  })

  it('INV-4 краснеет на подсаженном нарушении: нормализация заменена простым минусом', () => {
    const run = check(
      property(DEFAULT_YAW, YAW_ACTIONS, (defaultYaw, actions) => {
        const controls = withViolation(createControls(5, defaultYaw), {
          rotateLeft: (): void => {
            controls.rotationY.value -= ROTATE_STEP
          },
        })

        runActions(controls, actions)
        expectYawNormalized(controls)
      }),
      { numRuns: 100, examples: [[0, ['rotateLeft']]] },
    )

    expect(run.failed).toBe(true)
  })
})

describe('INV-5: процент масштаба не ниже 10 и равен 100 после resetZoom', () => {
  it('INV-5: держит процент по правилу округления и 100 после сброса масштаба', () => {
    assert(
      property(MIN_ZOOM, ACTIONS, (minZoom, actions) => {
        const controls = createControls(minZoom)
        controls.zoomLevel.value = FIT_DISTANCE

        for (const action of actions) {
          controls[action]()
          expectPercentRule(zoomPercent, controls.fitDistance.value, controls.zoomLevel.value)
        }

        controls.resetZoom()
        expect(zoomPercent(controls.fitDistance.value, controls.zoomLevel.value)).toBe(100)
      }),
      { numRuns: 100, examples: [[5, ['zoomOut', 'zoomOut', 'zoomOut', 'zoomOut', 'zoomOut']]] },
    )
  })

  it('INV-5 краснеет на подсаженном нарушении: Math.round заменён на Math.floor', () => {
    const violatingPercent = (fitDistance: number, zoomLevel: number): number =>
      Math.floor((fitDistance / zoomLevel) * 100)

    const run = check(
      property(ZOOM_LEVEL, (zoomLevel) => {
        expectPercentRule(violatingPercent, FIT_DISTANCE, zoomLevel)
      }),
      { numRuns: 100, examples: [[6]] },
    )

    expect(run.failed).toBe(true)
  })
})

describe('INV-6: наклон камеры всегда от -22.5 до 45', () => {
  it('INV-6: зажимает наклон при любой истории нажатий вверх и вниз', () => {
    assert(
      property(ELEVATION_ACTIONS, (actions) => {
        const controls = createControls(5)

        runActions(controls, actions)
        expectElevationInsideBounds(controls)
      }),
      { numRuns: 100, examples: ELEVATION_EXAMPLES },
    )
  })

  it('INV-6 краснеет на подсаженном нарушении: у потолка наклона убран Math.min', () => {
    const run = check(
      property(ELEVATION_ACTIONS, (actions) => {
        const controls = withViolation(createControls(5), {
          rotateUp: (): void => {
            controls.rotationX.value += ELEVATION_STEP
          },
        })

        runActions(controls, actions)
        expectElevationInsideBounds(controls)
      }),
      { numRuns: 100, examples: [[['rotateUp', 'rotateUp', 'rotateUp']]] },
    )

    expect(run.failed).toBe(true)
  })
})
