import { describe, expect, it } from 'vitest'
import { assert, constantFrom, property, uniqueArray } from 'fast-check'
import {
  DOWNLOAD_STEP_IDS,
  FLOW_ENTRY_STEP_IDS,
  STEP_CATALOG,
  STEP_IDS,
  stepPlanItems,
  type StepId,
} from '../stepIds'

const allStepIds = new Set<string>(Object.values(STEP_IDS))
const stepIdArbitrary = constantFrom<StepId>(...Object.values(STEP_IDS))

describe('STEP_IDS', () => {
  it('keeps ids unique', () => {
    expect(allStepIds.size).toBe(Object.values(STEP_IDS).length)
  })

  it('uses dotted lowercase literals', () => {
    for (const id of allStepIds) {
      expect(id).toMatch(/^[a-z]+(\.[a-z]+)*$/)
    }
  })
})

describe('DOWNLOAD_STEP_IDS', () => {
  it('contains only registered step ids', () => {
    for (const id of DOWNLOAD_STEP_IDS) {
      expect(allStepIds.has(id)).toBe(true)
    }
  })

  it('contains exactly the download-heavy steps', () => {
    expect([...DOWNLOAD_STEP_IDS].sort()).toEqual(
      [
        STEP_IDS.javaDownload,
        STEP_IDS.filesDownload,
        STEP_IDS.additiveDownload,
        STEP_IDS.syncDownload,
        STEP_IDS.mcJar,
        STEP_IDS.mcLibs,
        STEP_IDS.mcAssets,
        STEP_IDS.mcNatives,
        STEP_IDS.loader,
        STEP_IDS.modsOptionalDownload,
      ].sort(),
    )
  })
})

describe('STEP_CATALOG', () => {
  it('has a non-empty label for every registered step id', () => {
    expect(Object.keys(STEP_CATALOG).sort()).toEqual([...allStepIds].sort())
    for (const label of Object.values(STEP_CATALOG)) {
      expect(label.trim().length).toBeGreaterThan(0)
    }
  })

  it('builds plan items from the catalog', () => {
    const plan = stepPlanItems([STEP_IDS.mcJar, STEP_IDS.modsCheck])
    expect(plan).toEqual([
      { key: STEP_IDS.mcJar, label: 'Клиент игры' },
      { key: STEP_IDS.modsCheck, label: 'Моды' },
    ])
  })

  it('separates required files sync, required folders sync and cleanup steps', () => {
    expect(STEP_CATALOG[STEP_IDS.filesList]).toBe('Получение списка обязательных файлов')
    expect(STEP_CATALOG[STEP_IDS.filesDownload]).toBe('Синхронизация обязательных файлов')
    expect(STEP_CATALOG[STEP_IDS.additiveList]).toBe('Получение списка добавочных папок')
    expect(STEP_CATALOG[STEP_IDS.additiveDownload]).toBe('Синхронизация добавочных папок')
    expect(STEP_CATALOG[STEP_IDS.syncList]).toBe('Получение списка обязательных папок')
    expect(STEP_CATALOG[STEP_IDS.syncDownload]).toBe('Синхронизация обязательных папок')
    expect(STEP_CATALOG[STEP_IDS.syncClean]).toBe('Очистка лишних файлов')
  })
})

describe('stepPlanItems: свойства', () => {
  it('не теряет и не дублирует шаги и сохраняет порядок', () => {
    assert(
      property(uniqueArray(stepIdArbitrary, { maxLength: 8 }), (keys) => {
        const plan = stepPlanItems(keys)
        expect(plan.map((item) => item.key)).toEqual(keys)
        expect(plan.map((item) => item.label)).toEqual(keys.map((key) => STEP_CATALOG[key]))
        expect(new Set(plan.map((item) => item.key)).size).toBe(plan.length)
      }),
      { numRuns: 100 },
    )
  })
})

describe('FLOW_ENTRY_STEP_IDS', () => {
  it('contains only registered step ids', () => {
    for (const id of FLOW_ENTRY_STEP_IDS) {
      expect(allStepIds.has(id)).toBe(true)
    }
  })

  it('contains exactly the flow entry steps', () => {
    expect([...FLOW_ENTRY_STEP_IDS].sort()).toEqual([STEP_IDS.filesList, STEP_IDS.javaCheck].sort())
  })

  it('does not overlap the download steps', () => {
    for (const id of FLOW_ENTRY_STEP_IDS) {
      expect(DOWNLOAD_STEP_IDS.has(id)).toBe(false)
    }
  })
})
