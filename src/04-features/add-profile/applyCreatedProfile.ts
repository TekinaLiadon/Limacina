import { useCoreStore } from '@/05-entities'
import type { ProjectConfig } from '@/06-shared'
import { useProjectSwitch } from '@/04-features/project-switch/useProjectSwitch'
import { finalizeSession } from '@/04-features/accounts/finalizeSession'

export async function applyCreatedProfile(config: ProjectConfig): Promise<void> {
  const coreStore = useCoreStore()
  coreStore.addProject(config.projectName, config)
  useProjectSwitch().resetAccountsState()

  await finalizeSession()
}
