<script setup lang="ts">
import { computed } from 'vue'
import type { RouteStation } from '../meitetsu'

/**
 * Picks the stops of a train among the stations of its route. The first
 * station is where the train starts, so it is not a stop. The selection is a
 * list of kanji names; the parent turns it into whatever it stores.
 */
const props = defineProps<{
  stations: RouteStation[]
  modelValue: string[]
  presets?: { label: string; stops: string[] | 'all' }[]
}>()

const emit = defineEmits<{ (e: 'update:modelValue', v: string[]): void }>()

const candidates = computed(() => props.stations.slice(1))
const selected = computed(() => new Set(props.modelValue))

function toggle(kanji: string) {
  const next = new Set(selected.value)
  if (next.has(kanji)) next.delete(kanji)
  else next.add(kanji)
  // Keep the order of the route, and always stop at the last station.
  const last = props.stations[props.stations.length - 1]?.kanji
  if (last) next.add(last)
  emit('update:modelValue', candidates.value.map((s) => s.kanji).filter((k) => next.has(k)))
}

function apply(stops: string[] | 'all') {
  const all = candidates.value.map((s) => s.kanji)
  const want = new Set(stops === 'all' ? all : stops)
  emit('update:modelValue', all.filter((k) => want.has(k)))
}
</script>

<template>
  <div class="space-y-3">
    <div v-if="presets?.length" class="flex flex-wrap gap-2">
      <button
        v-for="p in presets"
        :key="p.label"
        type="button"
        @click="apply(p.stops)"
        class="px-3 py-1 rounded-lg text-xs font-semibold border border-slate-200 dark:border-slate-800 text-slate-600 dark:text-slate-300 hover:border-slate-400 cursor-pointer"
      >
        {{ p.label }}
      </button>
    </div>
    <div class="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-5 gap-x-4 gap-y-1.5">
      <label
        v-for="s in candidates"
        :key="s.kanji + s.code + s.number"
        class="flex items-center gap-2 text-sm text-slate-700 dark:text-slate-300 cursor-pointer"
      >
        <input
          type="checkbox"
          :checked="selected.has(s.kanji)"
          :disabled="s.kanji === stations[stations.length - 1]?.kanji"
          @change="toggle(s.kanji)"
          class="accent-[#C7000A]"
        />
        <span>{{ s.kanji }}</span>
        <span class="text-xs text-slate-400">{{ s.english }}</span>
      </label>
    </div>
  </div>
</template>
