<script setup lang="ts">
import { computed } from 'vue'
import { Dropdown, type DropdownOption } from '@/06-shared'
import SettingsSection from '../SettingsSection.vue'
import SettingsRow from '../SettingsRow.vue'
import MemorySlider from '../MemorySlider.vue'
import JvmPreset from '../JvmPreset.vue'

const props = defineProps<{
  javaVersion: number | null
  memoryRange: [number, number]
  jvmArgs: string
  maxMemoryLimit: number
  jvmArgsError: string
  cpuCores: number | null
  availableCpuCores: number
}>()

const emit = defineEmits<{
  'update:memoryRange': [value: [number, number]]
  'update:jvmArgs': [value: string]
  'update:cpuCores': [value: number | null]
}>()

const AUTO_CPU_CORES = 'auto'

const cpuCoresOptions = computed((): DropdownOption[] => {
  const options: DropdownOption[] = [{ value: AUTO_CPU_CORES, title: 'Авто (JVM определит сама)' }]
  for (let cores = 1; cores <= props.availableCpuCores; cores++) {
    options.push({ value: String(cores), title: String(cores) })
  }
  return options
})

const cpuCoresValue = computed((): string => (props.cpuCores === null ? AUTO_CPU_CORES : String(props.cpuCores)))

const handleCpuCoresSelect = (value: string): void => {
  emit('update:cpuCores', value === AUTO_CPU_CORES ? null : Number(value))
}

const handleJvmInput = (event: Event): void => {
  emit('update:jvmArgs', (event.target as HTMLTextAreaElement).value)
}

const formatMemory = (value: number): string => {
  if (value >= 1024) {
    return `${(value / 1024).toFixed(value % 1024 === 0 ? 0 : 1)}G`
  }
  return `${value}M`
}

const memoryRangeHint = computed((): string =>
  `${formatMemory(props.memoryRange[0])} - ${formatMemory(props.memoryRange[1])}`
)
</script>

<template>
  <SettingsSection title="Запуск" storage-key="project-run">
    <SettingsRow kind="slider" label="Память (min-max)" :hint="memoryRangeHint">
      <MemorySlider
        class="project-run__memory"
        :model-value="memoryRange"
        :max="maxMemoryLimit"
        @update:model-value="emit('update:memoryRange', $event)"
      />
    </SettingsRow>

    <SettingsRow label="Ядра CPU">
      <template #default="{ labelId }">
        <div class="project-run__cores">
          <Dropdown
            class="project-run__cores-control"
            :options="cpuCoresOptions"
            :model-value="cpuCoresValue"
            :aria-labelledby="labelId"
            @update:model-value="handleCpuCoresSelect"
          />
          <p v-if="cpuCores === 1" class="project-run__cores-warning">
            Одно ядро переключит сборщик мусора JVM на SerialGC
          </p>
        </div>
      </template>
    </SettingsRow>

    <SettingsRow label="Пресет">
      <template #default="{ labelId }">
        <JvmPreset
          class="project-run__preset"
          :jvm-args="jvmArgs"
          :java-version="javaVersion"
          :aria-labelledby="labelId"
          @update:jvm-args="emit('update:jvmArgs', $event)"
        />
      </template>
    </SettingsRow>

    <SettingsRow wide label="JVM аргументы">
      <template #default="{ labelId }">
        <div class="project-run__jvm">
          <textarea
            class="project-run__jvm-input"
            :value="jvmArgs"
            placeholder="-XX:+UseG1GC, -XX:MaxGCPauseMillis=50"
            :aria-invalid="jvmArgsError !== ''"
            :aria-labelledby="labelId"
            @input="handleJvmInput"
          />
          <p v-if="jvmArgsError" class="project-run__jvm-error">{{ jvmArgsError }}</p>
        </div>
      </template>
    </SettingsRow>
  </SettingsSection>
</template>

<style lang="scss">
.project-run {
  &__memory {
    .memory-slider__label {
      display: none;
    }

    .memory-slider__header {
      justify-content: flex-end;
    }
  }

  &__preset .jvm-preset__text {
    display: none;
  }

  &__cores {
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
    min-width: 0;
  }

  &__cores-control {
    width: 100%;
  }

  &__cores-warning {
    margin: 0;
    padding: var(--space-8);
    border-radius: var(--radius-badge);
    background: var(--error-bg);
    box-shadow: inset 0 0 0 1px var(--error-border);
    color: var(--error);
    font-size: var(--text-caption);
    line-height: var(--leading-caption);
    text-align: left;
  }

  &__jvm {
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
    min-width: 0;
  }

  &__jvm-input {
    width: 100%;
    min-height: var(--settings-textarea-height);
    padding: var(--space-8) var(--control-padding-x);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-input);
    background: var(--surface-input);
    color: var(--login-text-primary);
    font-family: var(--font-mono);
    font-size: var(--text-caption);
    line-height: var(--leading-mono);
    resize: vertical;

    &::placeholder {
      color: var(--login-text-muted);
    }

    &:focus {
      border-color: var(--border-strong);
      box-shadow: inset 0 -2px 0 var(--login-accent);
      outline: none;
    }

    &[aria-invalid='true'] {
      border-color: var(--error-border);
      box-shadow: inset 0 -2px 0 var(--error);
    }
  }

  &__jvm-error {
    margin: 0;
    font-size: var(--text-caption);
    line-height: var(--leading-caption);
    color: var(--error);
    text-align: left;
  }
}
</style>
