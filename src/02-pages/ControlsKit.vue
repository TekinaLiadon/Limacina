<script setup lang="ts">
import { ref } from 'vue'
import { Button, Checkbox, ConfirmPopup, Dropdown, Icon, IconButton, Input, MultiSelect, NavRow, PopupShell, Preloader, ProgressBar, PushNotification, SegmentedControl, Skeleton, Tooltip, type DropdownOption, type NotificationTone, type SegmentedOption } from '@/06-shared'
import { EmptyState, Pill } from '@/03-widgets'
import { useTheme } from '@/04-features'

useTheme()

const previewMode = ref<'dark' | 'light'>('dark')

const setPreviewMode = (mode: 'dark' | 'light'): void => {
  previewMode.value = mode
  document.documentElement.setAttribute('data-theme', mode === 'dark' ? 'default-dark' : 'default-light')
}

const previewModes: SegmentedOption<'dark' | 'light'>[] = [
  { value: 'dark', label: 'Тёмная тема' },
  { value: 'light', label: 'Светлая тема' },
]

const segmentModes: SegmentedOption<'day' | 'night' | 'auto'>[] = [
  { value: 'day', label: 'День' },
  { value: 'night', label: 'Ночь' },
  { value: 'auto', label: 'Авто', disabled: true },
]

const segmentViews: SegmentedOption<'catalog' | 'installed'>[] = [
  { value: 'catalog', label: 'Каталог' },
  { value: 'installed', label: 'Установленные', count: 12 },
]

const segmentIcons: SegmentedOption<'sun' | 'moon'>[] = [
  { value: 'sun', label: 'Солнце', tooltip: 'Светлая тема', ariaLabel: 'Солнце' },
  { value: 'moon', label: 'Луна', tooltip: 'Тёмная тема', ariaLabel: 'Луна' },
]

const segmentMode = ref<'day' | 'night' | 'auto'>('day')
const segmentView = ref<'catalog' | 'installed'>('catalog')
const segmentIcon = ref<'sun' | 'moon'>('sun')

const inputValue = ref<string>('Limacina')
const hintValue = ref<string>('')
const invalidValue = ref<string>('занято')
const disabledValue = ref<string>('недоступно')

const dropdownOptions: DropdownOption[] = [
  { title: 'Первый вариант', value: 'one' },
  { title: 'Второй вариант', value: 'two' },
  { title: 'Третий вариант', value: 'three' },
]

const dropdownValue = ref<string>('one')
const multiValue = ref<string[]>(['one', 'three'])
const checkboxValue = ref<boolean>(true)
const sliderValue = ref<number>(40)
const sliderLow = ref<number>(20)
const progressValue = ref<number>(65)

const notificationTone = ref<NotificationTone>('neutral')
const notificationVisible = ref<boolean>(false)
const notificationMessage = ref<string>('')

const confirmVisible = ref<boolean>(false)
const panelVisible = ref<boolean>(false)

const showNotification = (tone: NotificationTone, message: string): void => {
  notificationTone.value = tone
  notificationMessage.value = message
  notificationVisible.value = true
}
</script>

<template>
  <div class="controls-kit">
    <header class="controls-kit__head">
      <h2 class="controls-kit__title">Витрина контролов</h2>
      <p class="controls-kit__caption">
        Состояния листа 02: покой, наведение, нажатие, недоступность, загрузка, фокус. Наведение, нажатие и фокус показываются живым взаимодействием, недоступность и загрузка задаются props.
      </p>
      <div class="controls-kit__row">
        <SegmentedControl
          aria-label="Режим показа"
          :options="previewModes"
          :model-value="previewMode"
          @update:model-value="setPreviewMode"
        />
        <span class="controls-kit__caption">Режим показа: {{ previewMode }}</span>
      </div>
    </header>

    <section class="controls-kit__section">
      <h3 class="controls-kit__heading">Кнопки</h3>
      <p class="controls-kit__caption">Четыре вида, шесть состояний, три высоты и круглая кнопка tool-button.</p>
      <div class="controls-kit__row">
        <Button class="btn-primary">Primary</Button>
        <Button class="btn-secondary">Secondary</Button>
        <Button class="btn-quiet">Quiet</Button>
        <Button class="btn-danger">Danger</Button>
      </div>
      <div class="controls-kit__row">
        <Button class="btn-primary btn-sm">Высота 32</Button>
        <Button class="btn-primary">Высота 40</Button>
        <Button class="btn-primary btn-lg">Высота 48</Button>
      </div>
      <div class="controls-kit__row">
        <Button class="btn-secondary" is-disabled>Недоступна</Button>
        <Button class="btn-secondary" is-loading>Загрузка</Button>
        <button type="button" class="controls-kit__tool-button" aria-label="Круглая кнопка плюс">
          <Icon type="plus" />
        </button>
        <button type="button" class="controls-kit__tool-button" aria-label="Круглая кнопка минус" disabled>
          <Icon type="minus" />
        </button>
      </div>
    </section>

    <section class="controls-kit__section">
      <h3 class="controls-kit__heading">Строки навигации</h3>
      <p class="controls-kit__caption">NavRow: покой, наведение, нажатие, фокус, активная, вложенная, со значком и недоступная строка.</p>
      <div class="controls-kit__column">
        <NavRow label="Главная" icon="home" />
        <NavRow label="Настройки" icon="settings" active />
        <NavRow label="Вложенная строка" icon="puzzle" nested />
        <NavRow label="Со значком" icon="referrals" :badge-count="3" />
        <NavRow label="Моды" icon="console" locked lock-reason="Недоступно в демонстрации" />
      </div>
    </section>

    <section class="controls-kit__section">
      <h3 class="controls-kit__heading">Поля ввода</h3>
      <p class="controls-kit__caption">Input: покой, фокус, наведение, нажатие, подсказка, ошибка и недоступность.</p>
      <div class="controls-kit__column">
        <Input v-model="inputValue" label="Имя профиля" placeholder="Например, Limacina" />
        <Input v-model="hintValue" label="С подсказкой" placeholder="Введите значение" hint="Используется в заголовке окна" />
        <Input v-model="invalidValue" label="С ошибкой" invalid hint="Имя уже занято" />
        <Input v-model="disabledValue" label="Недоступное" disabled />
      </div>
    </section>

    <section class="controls-kit__section">
      <h3 class="controls-kit__heading">Выпадающие списки</h3>
      <p class="controls-kit__caption">Dropdown, MultiSelect и их основа SelectBase: закрытый, открытый, выбранный и недоступный вид.</p>
      <span id="controls-kit-dropdown-label" class="controls-kit__caption">Одиночный выбор</span>
      <div class="controls-kit__row">
        <Dropdown v-model="dropdownValue" :options="dropdownOptions" aria-labelledby="controls-kit-dropdown-label" />
        <Dropdown v-model="dropdownValue" :options="dropdownOptions" disabled />
      </div>
      <span class="controls-kit__caption">Множественный выбор</span>
      <div class="controls-kit__row">
        <MultiSelect v-model="multiValue" :options="dropdownOptions" clearable />
        <MultiSelect v-model="multiValue" :options="dropdownOptions" disabled />
      </div>
    </section>

    <section class="controls-kit__section">
      <h3 class="controls-kit__heading">Флажки и сегменты</h3>
      <p class="controls-kit__caption">Checkbox, сегменты и пилюля switch-pill в покое, наведении, нажатии, фокусе и недоступности.</p>
      <div class="controls-kit__row">
        <Checkbox v-model="checkboxValue" label="Отмечен" />
        <Checkbox :model-value="false" label="Не отмечен" />
        <Checkbox :model-value="true" label="Недоступен" disabled />
      </div>
      <div class="controls-kit__row">
        <SegmentedControl v-model="segmentMode" aria-label="Время суток" :options="segmentModes" />
        <SegmentedControl v-model="segmentView" semantics="tabs" aria-label="Режим модов" :options="segmentViews" stretch />
        <SegmentedControl v-model="segmentIcon" variant="icons" aria-label="Значок темы" :options="segmentIcons">
          <template #default="{ option }">
            <Icon :type="option.value" />
          </template>
        </SegmentedControl>
        <button type="button" class="controls-kit__switch-pill">Пилюля</button>
        <button type="button" class="controls-kit__switch-pill controls-kit__switch-pill--active">Пилюля активна</button>
        <button type="button" class="controls-kit__switch-pill" disabled>Пилюля недоступна</button>
      </div>
    </section>

    <section class="controls-kit__section">
      <h3 class="controls-kit__heading">Значки, счётчик, точка, ползунок и прогресс</h3>
      <p class="controls-kit__caption">badge, badge-count, status-dot, slider-* и ProgressBar.</p>
      <div class="controls-kit__row">
        <span class="controls-kit__badge">Нейтральный</span>
        <span class="controls-kit__badge-accent">Акцент</span>
        <span class="controls-kit__badge-success">Успех</span>
        <span class="controls-kit__badge-error">Ошибка</span>
        <span class="controls-kit__badge-quiet">Тихий</span>
        <span class="controls-kit__badge-dot">С точкой</span>
      </div>
      <div class="controls-kit__row">
        <span class="controls-kit__badge-count">3</span>
        <span class="controls-kit__badge-count controls-kit__badge-count--accent">12</span>
        <span class="controls-kit__badge-count controls-kit__badge-count--fill">99+</span>
      </div>
      <div class="controls-kit__row">
        <span class="controls-kit__status-dot">Ожидание</span>
        <span class="controls-kit__status-dot controls-kit__status-dot--success">Готово</span>
        <span class="controls-kit__status-dot controls-kit__status-dot--error">Ошибка</span>
        <span class="controls-kit__status-dot controls-kit__status-dot--accent">Акцент</span>
      </div>
      <div class="controls-kit__slider">
        <div class="controls-kit__slider__header">
          <label class="controls-kit__slider__label" for="controls-kit-slider">Ползунок</label>
          <span class="controls-kit__slider__value">{{ sliderValue }}%</span>
        </div>
        <div class="controls-kit__slider__track">
          <div class="controls-kit__slider__fill" :style="{ width: `${sliderValue}%` }" />
          <input id="controls-kit-slider" v-model.number="sliderValue" type="range" min="0" max="100" class="controls-kit__slider__input" />
        </div>
      </div>
      <div class="controls-kit__slider">
        <div class="controls-kit__slider__header">
          <label class="controls-kit__slider__label" for="controls-kit-slider-low">Память (min-max)</label>
          <span class="controls-kit__slider__value">{{ sliderLow }} - {{ sliderValue }}%</span>
        </div>
        <div class="controls-kit__slider__track">
          <div class="controls-kit__slider__fill controls-kit__slider__fill--dual" :style="{ left: `${sliderLow}%`, right: `${100 - sliderValue}%` }" />
          <input id="controls-kit-slider-low" v-model.number="sliderLow" type="range" min="0" max="100" class="controls-kit__slider__input controls-kit__slider__input--lower" />
          <input type="range" min="0" max="100" class="controls-kit__slider__input" :value="sliderValue" aria-label="Верхняя граница" @input="sliderValue = Number(($event.target as HTMLInputElement).value)" />
        </div>
      </div>
      <div class="controls-kit__column">
        <ProgressBar :progress="progressValue" aria-label="Прогресс витрины" />
        <ProgressBar :progress="0" aria-label="Пустой прогресс" :show-label="false" />
        <ProgressBar :progress="100" aria-label="Полный прогресс" />
      </div>
    </section>

    <section class="controls-kit__section">
      <h3 class="controls-kit__heading">Карточки, меню, панель, заглушка и плашки</h3>
      <p class="controls-kit__caption">card-surface, subtle-card, menu-panel с menu-row, tool-panel с tool-divider, Skeleton и notice трёх тонов.</p>
      <div class="controls-kit__row">
        <div class="controls-kit__card">card-surface</div>
        <div class="controls-kit__subtle-card">subtle-card</div>
      </div>
      <div class="controls-kit__menu-panel">
        <button type="button" class="controls-kit__menu-row">Строка меню</button>
        <button type="button" class="controls-kit__menu-row controls-kit__menu-row--selected">Выбранная строка</button>
      </div>
      <div class="controls-kit__tool-panel">
        <button type="button" class="controls-kit__tool-button" aria-label="Добавить">
          <Icon type="plus" />
        </button>
        <span class="controls-kit__tool-divider" />
        <button type="button" class="controls-kit__tool-button" aria-label="Убрать">
          <Icon type="minus" />
        </button>
      </div>
      <div class="controls-kit__column">
        <Skeleton variant="line" />
        <Skeleton variant="list-item" :lines="3" />
        <Skeleton variant="card" />
      </div>
      <div class="controls-kit__column">
        <p class="controls-kit__notice">Информационная плашка</p>
        <p class="controls-kit__notice controls-kit__notice--success">Успешно сохранено</p>
        <p class="controls-kit__notice controls-kit__notice--error">Не удалось сохранить</p>
      </div>
    </section>

    <section class="controls-kit__section">
      <h3 class="controls-kit__heading">Подсказка, уведомление, окна и прелоадер</h3>
      <p class="controls-kit__caption">Tooltip, PushNotification с тонами, ConfirmPopup, PopupShell и Preloader.</p>
      <div class="controls-kit__row">
        <Tooltip content="Подсказка к контролу">
          <Button class="btn-secondary">Навести на подсказку</Button>
        </Tooltip>
        <Tooltip content="Недоступная подсказка" disabled>
          <Button class="btn-quiet" is-disabled>Подсказка недоступна</Button>
        </Tooltip>
      </div>
      <div class="controls-kit__row">
        <Button class="btn-quiet" @click="showNotification('neutral', 'Нейтральное уведомление')">Нейтральное</Button>
        <Button class="btn-quiet" @click="showNotification('success', 'Изменения сохранены')">Успех</Button>
        <Button class="btn-quiet" @click="showNotification('error', 'Не удалось сохранить изменения')">Ошибка</Button>
        <Button class="btn-quiet" @click="showNotification('accent', 'Акцентное уведомление')">Акцент</Button>
      </div>
      <div class="controls-kit__row">
        <Button class="btn-secondary" @click="confirmVisible = true">Открыть окно подтверждения</Button>
        <Button class="btn-secondary" @click="panelVisible = true">Открыть панель</Button>
      </div>
      <div class="controls-kit__preloader-frame">
        <Preloader text="Загрузка витрины" local />
      </div>
      <PushNotification :message="notificationMessage" :visible="notificationVisible" :tone="notificationTone" />
      <ConfirmPopup
        :visible="confirmVisible"
        title="Удалить профиль?"
        message="Действие нельзя отменить."
        confirm-label="Удалить"
        cancel-label="Отмена"
        tone="danger"
        @confirm="confirmVisible = false"
        @cancel="confirmVisible = false"
      />
      <PopupShell :visible="panelVisible" aria-label="Демонстрационная панель" @close="panelVisible = false">
        <p class="controls-kit__caption">Содержимое панели PopupShell.</p>
        <Button class="btn-primary" @click="panelVisible = false">Закрыть</Button>
      </PopupShell>
    </section>

    <section class="controls-kit__section">
      <h3 class="controls-kit__heading">Новые модули: IconButton, Pill, EmptyState и NavRow с колонкой</h3>
      <p class="controls-kit__caption">IconButton трёх размеров, Pill во всех состояниях, EmptyState и NavRow column со слотами.</p>
      <div class="controls-kit__row">
        <IconButton label="Добавить (24)" icon="plus" :size="24" />
        <IconButton label="Добавить (32)" icon="plus" :size="32" />
        <IconButton label="Добавить (36)" icon="plus" :size="36" />
        <IconButton label="Недоступно" icon="trash" disabled />
      </div>
      <div class="controls-kit__row">
        <Pill label="Проект">
          <template #leading>
            <span class="controls-kit__pill-dot" />
          </template>
        </Pill>
        <Pill label="Активный" active>
          <template #trailing>
            <Icon type="swap" />
          </template>
        </Pill>
        <Pill label="Закрываемая" closable />
        <Pill label="Со счётчиком" active>
          <template #count>3</template>
        </Pill>
        <Pill label="Недоступная" disabled />
      </div>
      <div class="controls-kit__row">
        <NavRow class="controls-kit__nav-column" label="Главная" icon="home" column active />
        <NavRow class="controls-kit__nav-column" label="Моды" icon="puzzle" column :badge-count="2" />
      </div>
      <EmptyState title="Пока пусто" text="Здесь появятся элементы после загрузки">
        <template #icon>
          <Icon type="console" />
        </template>
        <Button class="btn-secondary">Действие</Button>
      </EmptyState>
    </section>

    <section class="controls-kit__section">
      <h3 class="controls-kit__heading">Типографика, отступы и кольца</h3>
      <p class="controls-kit__caption">Роли text, пресеты padding и токены колец.</p>
      <div class="controls-kit__column">
        <span class="controls-kit__text controls-kit__text--title">title · primary</span>
        <span class="controls-kit__text controls-kit__text--heading-sm">heading-sm · secondary</span>
        <span class="controls-kit__text controls-kit__text--heading-xs">heading-xs · accent</span>
        <span class="controls-kit__text controls-kit__text--body">body · primary</span>
        <span class="controls-kit__text controls-kit__text--body-sm">body-sm · secondary</span>
        <span class="controls-kit__text controls-kit__text--caption">caption · muted</span>
        <span class="controls-kit__text controls-kit__text--mono">mono · secondary</span>
        <span class="controls-kit__text controls-kit__text--error">button · error</span>
        <span class="controls-kit__text controls-kit__text--on-accent">button · on-accent</span>
      </div>
      <div class="controls-kit__row">
        <span class="controls-kit__pad controls-kit__pad--item">pad-item</span>
        <span class="controls-kit__pad controls-kit__pad--control">pad-control</span>
        <span class="controls-kit__pad controls-kit__pad--card">pad-card</span>
        <span class="controls-kit__pad controls-kit__pad--panel">pad-panel</span>
        <span class="controls-kit__pad controls-kit__pad--popup">pad-popup</span>
      </div>
      <div class="controls-kit__row">
        <span class="controls-kit__ring controls-kit__ring--accent">ring-accent</span>
        <span class="controls-kit__ring controls-kit__ring--error">ring-error</span>
        <span class="controls-kit__ring controls-kit__ring--surface">ring-surface</span>
        <span class="controls-kit__ring controls-kit__ring--inset">elevation-inset</span>
      </div>
    </section>
  </div>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

@mixin status-dot($tone: muted) {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: var(--text-body-sm);
  line-height: var(--leading-body-sm);
  color: var(--login-text-secondary);

  &::before {
    content: '';
    width: var(--indicator-dot-size);
    height: var(--indicator-dot-size);
    border-radius: var(--radius-circle);
    background: currentcolor;
    flex-shrink: 0;
  }

  &__suffix {
    font-size: var(--text-caption);
    margin-left: var(--space-8);
  }

  @if $tone == success {
    &::before {
      background: var(--success);
    }
  } @else if $tone == error {
    color: var(--error);

    &::before {
      background: var(--error);
    }
  } @else if $tone == accent {
    &::before {
      background: var(--accent-text);
    }
  } @else if $tone == muted {
    color: var(--login-text-muted);

    &::before {
      background: var(--login-text-muted);
    }
  }
}

@mixin menu-row {
  @include mixins.menu-item-base;

  gap: var(--space-8);
  height: calc(var(--control-height) - var(--space-4));
  padding: 0 var(--space-8);
  font-size: var(--text-button);

  &--selected {
    color: var(--login-text-primary);

    &::after {
      content: '';
      margin-left: auto;
      color: var(--accent-text);

      @include mixins.status-glyph(check, var(--space-16));
    }
  }
}

.controls-kit {
  @include mixins.page-scaffold(var(--page-max-width-wide));

  gap: var(--section-gap);
  height: auto;
  min-height: 100%;
  text-align: left;

  &__head {
    display: flex;
    flex-direction: column;
    gap: var(--element-gap);
  }

  &__title {
    margin: 0;
  }

  &__heading {
    margin: 0;
  }

  &__caption {
    @include mixins.caption-hint(left);

    margin: 0;
  }

  &__row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--element-gap);
  }

  &__column {
    display: flex;
    flex-direction: column;
    gap: var(--element-gap);
  }

  &__section {
    @include mixins.card-surface;

    display: flex;
    flex-direction: column;
    gap: var(--element-gap);
    padding: var(--card-padding);
  }

  &__tool-button {
    @include mixins.tool-button;
  }

  &__tool-panel {
    @include mixins.tool-panel;
  }

  &__tool-divider {
    @include mixins.tool-divider;
  }

  &__switch-pill {
    @include mixins.switch-pill;
  }

  &__badge {
    @include mixins.badge;
  }

  &__badge-accent {
    @include mixins.badge($tone: accent);
  }

  &__badge-success {
    @include mixins.badge($tone: success);
  }

  &__badge-error {
    @include mixins.badge($tone: error);
  }

  &__badge-quiet {
    @include mixins.badge($tone: quiet);
  }

  &__badge-dot {
    @include mixins.badge($dot: true);
  }

  &__badge-count {
    @include mixins.badge-count;

    &--accent {
      @include mixins.badge-count($tone: accent);
    }

    &--fill {
      @include mixins.badge-count($tone: fill);
    }
  }

  &__status-dot {
    @include status-dot;

    &--success {
      @include status-dot(success);
    }

    &--error {
      @include status-dot(error);
    }

    &--accent {
      @include status-dot(accent);
    }
  }

  &__slider {
    @include mixins.slider-header;

    display: flex;
    flex-direction: column;
    gap: var(--space-12);

    &__track {
      @include mixins.slider-track;
    }

    &__fill {
      @include mixins.slider-fill;

      left: 0;

      &--dual {
        left: unset;
        right: unset;
      }
    }

    &__input {
      @include mixins.slider-input;

      &--lower {
        z-index: var(--z-content);
        pointer-events: none;
      }
    }
  }

  &__card {
    @include mixins.card-surface;

    padding: var(--card-padding);
    min-width: var(--space-48);
  }

  &__subtle-card {
    @include mixins.subtle-card;

    min-width: var(--space-48);
  }

  &__menu-panel {
    @include mixins.menu-panel;

    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    max-width: calc(var(--sidebar-width) * 1.5);
  }

  &__menu-row {
    @include menu-row;
  }

  &__notice {
    @include mixins.notice(info);

    margin: 0;

    &--success {
      @include mixins.notice(success);
    }

    &--error {
      @include mixins.notice(error);
    }
  }

  &__preloader-frame {
    position: relative;
    height: calc(var(--space-48) * 2);
    border-radius: var(--radius-card);
    overflow: hidden;
  }

  &__pill-dot {
    @include mixins.box(var(--space-8));

    background: var(--login-accent);
  }

  &__nav-column {
    width: calc(var(--sidebar-width) / 2);
  }

  &__text {
    display: block;

    &--title {
      @include mixins.text(title, primary);
    }

    &--heading-sm {
      @include mixins.text(heading-sm, secondary);
    }

    &--heading-xs {
      @include mixins.text(heading-xs, accent);
    }

    &--body {
      @include mixins.text(body, primary);
    }

    &--body-sm {
      @include mixins.text(body-sm, secondary);
    }

    &--caption {
      @include mixins.text(caption, muted);
    }

    &--mono {
      @include mixins.text(mono, secondary);
    }

    &--error {
      @include mixins.text(button, error);
    }

    &--on-accent {
      @include mixins.text(button, on-accent);
    }
  }

  &__pad {
    @include mixins.text(caption, secondary);

    border-radius: var(--radius-card);
    background: var(--surface-light);

    &--item {
      padding: var(--pad-item);
    }

    &--control {
      padding: var(--pad-control);
    }

    &--card {
      padding: var(--pad-card);
    }

    &--panel {
      padding: var(--pad-panel);
    }

    &--popup {
      padding: var(--pad-popup);
    }
  }

  &__ring {
    @include mixins.text(caption, secondary);

    padding: var(--pad-item);
    border-radius: var(--radius-card);
    background: var(--surface-light);

    &--accent {
      box-shadow: var(--ring-accent);
    }

    &--error {
      box-shadow: var(--ring-error);
    }

    &--surface {
      box-shadow: var(--ring-surface);
    }

    &--inset {
      box-shadow: var(--elevation-inset);
    }
  }
}
</style>
