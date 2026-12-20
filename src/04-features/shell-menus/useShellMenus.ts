import { inject, provide, type InjectionKey } from 'vue'

export interface ShellMenus {
  openAccountMenu: (rect: DOMRect) => void
  openProjectMenu: (rect: DOMRect) => void
}

const SHELL_MENUS_KEY: InjectionKey<ShellMenus> = Symbol('shell-menus')

export function provideShellMenus(menus: ShellMenus): void {
  provide(SHELL_MENUS_KEY, menus)
}

export function useShellMenus(): ShellMenus | null {
  return inject(SHELL_MENUS_KEY, null)
}
