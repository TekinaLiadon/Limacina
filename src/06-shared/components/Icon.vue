<script setup lang="ts">
import type { Component } from 'vue'
import type { IconType } from '@/06-shared/types'
import ArrowRight from './svg/ArrowRight.vue'
import AutoRotate from './svg/AutoRotate.vue'
import Collapse from './svg/Collapse.vue'
import ChevronDown from './svg/ChevronDown.vue'
import Console from './svg/Console.vue'
import Fullscreen from './svg/Fullscreen.vue'
import Copy from './svg/Copy.vue'
import Download from './svg/Download.vue'
import Folder from './svg/Folder.vue'
import Home from './svg/Home.vue'
import Lock from './svg/Lock.vue'
import Minus from './svg/Minus.vue'
import Moon from './svg/Moon.vue'
import Pause from './svg/Pause.vue'
import Play from './svg/Play.vue'
import Plus from './svg/Plus.vue'
import Puzzle from './svg/Puzzle.vue'
import Referrals from './svg/Referrals.vue'
import Repeat from './svg/Repeat.vue'
import Refresh from './svg/Refresh.vue'
import ResetView from './svg/ResetView.vue'
import RotateDown from './svg/RotateDown.vue'
import RotateLeft from './svg/RotateLeft.vue'
import RotateRight from './svg/RotateRight.vue'
import RotateUp from './svg/RotateUp.vue'
import Search from './svg/Search.vue'
import Settings from './svg/Settings.vue'
import Stop from './svg/Stop.vue'
import Sun from './svg/Sun.vue'
import Swap from './svg/Swap.vue'
import Trash from './svg/Trash.vue'
import Upload from './svg/Upload.vue'
import User from './svg/User.vue'

const ICONS: Record<IconType, Component> = {
  home: Home,
  referrals: Referrals,
  settings: Settings,
  puzzle: Puzzle,
  'chevron-down': ChevronDown,
  'arrow-right': ArrowRight,
  console: Console,
  copy: Copy,
  trash: Trash,
  upload: Upload,
  download: Download,
  folder: Folder,
  refresh: Refresh,
  lock: Lock,
  play: Play,
  pause: Pause,
  stop: Stop,
  search: Search,
  moon: Moon,
  sun: Sun,
  'rotate-left': RotateLeft,
  'rotate-right': RotateRight,
  'rotate-up': RotateUp,
  'rotate-down': RotateDown,
  'auto-rotate': AutoRotate,
  'reset-view': ResetView,
  fullscreen: Fullscreen,
  collapse: Collapse,
  repeat: Repeat,
  plus: Plus,
  minus: Minus,
  swap: Swap,
  user: User,
}

defineProps<{
  type: IconType
}>()
</script>

<template>
  <component :is="ICONS[type]" />
</template>
