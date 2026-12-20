import type { SegmentedOption } from '@/06-shared'
import { MODEL_TAB_LABELS, MODEL_TAB_TITLES } from './copy'

export type ModelSubTab = 'cpm' | 'bbmodel' | 'figura'

export const MODEL_SUB_TABS: readonly SegmentedOption<ModelSubTab>[] = [
  { value: 'cpm', label: MODEL_TAB_LABELS.cpm, tooltip: MODEL_TAB_TITLES.cpm },
  { value: 'bbmodel', label: MODEL_TAB_LABELS.blockbench, tooltip: MODEL_TAB_TITLES.blockbench },
  { value: 'figura', label: MODEL_TAB_LABELS.figura, tooltip: MODEL_TAB_TITLES.figura },
]
