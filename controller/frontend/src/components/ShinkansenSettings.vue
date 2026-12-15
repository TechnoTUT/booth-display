<script setup lang="ts">
import { ref, computed, onMounted } from 'vue'
import { Save, CheckCircle2, AlertTriangle, TramFront, Plus, Trash2, ArrowUp, ArrowDown } from 'lucide-vue-next'
import type { ShinkansenConfig, ShinkansenTrain } from '../types'
import StopPicker from './StopPicker.vue'
import { tokaido, stopPatterns } from '../shinkansen'

const config = ref<ShinkansenConfig | null>(null)
const pattern = ref<'nozomi' | 'hikari' | 'kodama'>('nozomi')
const message = ref('')
const messageType = ref<'success' | 'error' | ''>('')
const saving = ref(false)

const patterns = [
  { key: 'nozomi', label: 'Nozomi' },
  { key: 'hikari', label: 'Hikari' },
  { key: 'kodama', label: 'Kodama' }
] as const

const seats = [
  { key: 'reserved', label: 'Reserved (指定席)' },
  { key: 'non_reserved', label: 'Non-reserved (自由席)' },
  { key: 'green', label: 'Green Car (グリーン車)' }
] as const

const colors = [
  { key: 'car_color', label: 'Car number box' },
  { key: 'reserved_color', label: 'Reserved text' },
  { key: 'non_reserved_color', label: 'Non-reserved text' },
  { key: 'green_color', label: 'Green Car text' },
  { key: 'stops_color', label: 'Stop list' },
  { key: 'line_color', label: 'Lines' }
] as const

const input =
  'w-full bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800 rounded-lg px-2.5 py-1.5 text-sm text-slate-800 dark:text-slate-100 focus:outline-none focus:ring-1 focus:ring-[#C7000A]'
const small =
  'bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800 rounded-lg p-1.5 text-slate-500 hover:text-slate-900 dark:hover:text-slate-100 cursor-pointer disabled:opacity-30'

const train = computed<ShinkansenTrain | null>(() => (config.value ? config.value[pattern.value] : null))

async function load() {
  try {
    const res = await fetch('/api/shinkansen')
    if (!res.ok) throw new Error(await res.text())
    config.value = await res.json()
  } catch (e) {
    show('error', `Failed to load the Shinkansen display: ${e instanceof Error ? e.message : e}`)
  }
}

function show(type: 'success' | 'error', text: string) {
  messageType.value = type
  message.value = text
  if (type === 'success') setTimeout(() => (message.value = ''), 4000)
}

// Picking stops from the line. A train to Tokyo runs the line backwards.
const direction = ref<'down' | 'up'>('down')
const ordered = computed(() => (direction.value === 'down' ? tokaido.stations : [...tokaido.stations].reverse()))
const picked = computed(() => train.value?.stops.map((s) => s.ja) ?? [])

function setStops(kanji: string[]) {
  if (!train.value) return
  const byName = new Map(tokaido.stations.map((s) => [s.kanji, s]))
  train.value.stops = kanji.flatMap((k) => {
    const s = byName.get(k)
    return s ? [{ ja: s.kanji, en: s.english }] : []
  })
  const last = ordered.value[ordered.value.length - 1]
  train.value.destination = { ja: last.kanji, en: last.english }
}

// The presets are listed from Tokyo. The same stations stop a train to Tokyo,
// except that it starts at Shin-Osaka and ends at Tokyo.
const directionPatterns = computed(() =>
  stopPatterns.map((p) => ({
    label: p.label,
    stops:
      p.stops === 'all' || direction.value === 'down' ? p.stops : [...p.stops.filter((k) => k !== '新大阪'), '東京']
  }))
)

function changeDirection() {
  // Keep the stops that are still on the way, in the new order.
  setStops(picked.value)
}

function addStop() {
  train.value?.stops.push({ ja: '', en: '' })
}

function removeStop(i: number) {
  train.value?.stops.splice(i, 1)
}

function moveStop(i: number, by: number) {
  const stops = train.value?.stops
  if (!stops || i + by < 0 || i + by >= stops.length) return
  stops.splice(i + by, 0, ...stops.splice(i, 1))
}

async function save() {
  if (!config.value) return
  saving.value = true
  try {
    const res = await fetch('/api/shinkansen', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(config.value)
    })
    if (!res.ok) throw new Error((await res.text()).trim())
    config.value = await res.json()
    show('success', 'Shinkansen display saved and applied.')
  } catch (e) {
    show('error', e instanceof Error ? e.message : String(e))
  } finally {
    saving.value = false
  }
}

onMounted(load)
</script>

<template>
  <div class="bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 rounded-2xl p-6 shadow-sm space-y-6">
    <div class="flex items-center justify-between gap-4">
      <div class="flex items-center gap-2.5">
        <div class="p-2 rounded-lg bg-sky-500/10 text-sky-600 dark:text-sky-400">
          <TramFront class="w-5 h-5" />
        </div>
        <div>
          <h2 class="text-xs font-bold text-slate-500 dark:text-slate-400 uppercase tracking-wider mb-1">Shinkansen Display (N700S)</h2>
          <p class="text-sm text-slate-600 dark:text-slate-300">
            One train for each of Nozomi, Hikari and Kodama. The sign alternates Japanese and English, and shows the BPM after each stop list.
          </p>
        </div>
      </div>
      <button
        @click="save"
        :disabled="!config || saving"
        class="bg-[#C7000A] hover:bg-[#b00009] disabled:opacity-50 text-white font-semibold py-2 px-5 rounded-xl shadow-md shadow-[#C7000A]/20 transition flex items-center gap-2 text-sm cursor-pointer"
      >
        <Save class="w-4 h-4" />
        <span>Save & Apply Shinkansen Display</span>
      </button>
    </div>

    <div
      v-if="message"
      class="p-3.5 rounded-xl text-sm font-medium flex items-center gap-2.5"
      :class="messageType === 'success' ? 'bg-emerald-50 dark:bg-emerald-950/50 text-emerald-700 dark:text-emerald-300 border border-emerald-200 dark:border-emerald-800' : 'bg-rose-50 dark:bg-rose-950/50 text-rose-700 dark:text-rose-300 border border-rose-200 dark:border-rose-800'"
    >
      <CheckCircle2 v-if="messageType === 'success'" class="w-4 h-4 text-emerald-500" />
      <AlertTriangle v-else class="w-4 h-4 text-rose-500" />
      <span>{{ message }}</span>
    </div>

    <div v-if="config && train" class="space-y-6">
      <div class="flex gap-2">
        <button
          v-for="p in patterns"
          :key="p.key"
          @click="pattern = p.key"
          :class="[
            'px-4 py-1.5 rounded-lg text-sm font-semibold border cursor-pointer transition',
            pattern === p.key
              ? 'bg-[#C7000A] border-[#C7000A] text-white'
              : 'border-slate-200 dark:border-slate-800 text-slate-600 dark:text-slate-300 hover:border-slate-400'
          ]"
        >
          {{ p.label }}
        </button>
      </div>

      <div class="grid grid-cols-2 md:grid-cols-4 gap-4">
        <label class="space-y-1.5 text-xs font-semibold text-slate-600 dark:text-slate-400">
          <span>Name (日本語)</span>
          <input type="text" v-model="train.name.ja" maxlength="32" :class="input" />
        </label>
        <label class="space-y-1.5 text-xs font-semibold text-slate-600 dark:text-slate-400">
          <span>Name (English)</span>
          <input type="text" v-model="train.name.en" maxlength="32" :class="input" />
        </label>
        <label class="space-y-1.5 text-xs font-semibold text-slate-600 dark:text-slate-400">
          <span>Train number (without 号)</span>
          <input type="text" v-model="train.number" maxlength="8" :class="input" />
        </label>
        <label class="space-y-1.5 text-xs font-semibold text-slate-600 dark:text-slate-400">
          <span>Car number</span>
          <input type="text" v-model="train.car" maxlength="8" :class="input" />
        </label>
        <label class="space-y-1.5 text-xs font-semibold text-slate-600 dark:text-slate-400">
          <span>Destination (日本語)</span>
          <input type="text" v-model="train.destination.ja" maxlength="32" :class="input" />
        </label>
        <label class="space-y-1.5 text-xs font-semibold text-slate-600 dark:text-slate-400">
          <span>Destination (English)</span>
          <input type="text" v-model="train.destination.en" maxlength="32" :class="input" />
        </label>
        <label class="space-y-1.5 text-xs font-semibold text-slate-600 dark:text-slate-400 col-span-2">
          <span>Seat type of this car</span>
          <select v-model="train.seat" :class="input">
            <option v-for="s in seats" :key="s.key" :value="s.key">{{ s.label }}</option>
          </select>
        </label>
      </div>

      <div class="space-y-3">
        <h3 class="text-xs font-bold text-slate-500 dark:text-slate-400 uppercase tracking-wider">Pick the stops from the Tokaido Shinkansen</h3>
        <label class="inline-flex items-center gap-2 text-xs font-semibold text-slate-600 dark:text-slate-400">
          <span>Direction</span>
          <select v-model="direction" @change="changeDirection" :class="input + ' !w-auto'">
            <option value="down">Down: Tokyo to Shin-Osaka</option>
            <option value="up">Up: Shin-Osaka to Tokyo</option>
          </select>
        </label>
        <StopPicker :stations="ordered" :model-value="picked" :presets="directionPatterns" @update:model-value="setStops" />
      </div>

      <div class="space-y-2">
        <h3 class="text-xs font-bold text-slate-500 dark:text-slate-400 uppercase tracking-wider">Stops, in order</h3>
        <div v-for="(stop, i) in train.stops" :key="i" class="flex items-center gap-2">
          <span class="w-6 text-right text-xs text-slate-400 font-mono">{{ i + 1 }}</span>
          <input type="text" v-model="stop.ja" maxlength="32" placeholder="日本語" :class="input" />
          <input type="text" v-model="stop.en" maxlength="32" placeholder="English" :class="input" />
          <button :class="small" :disabled="i === 0" @click="moveStop(i, -1)" title="Move up"><ArrowUp class="w-4 h-4" /></button>
          <button :class="small" :disabled="i === train.stops.length - 1" @click="moveStop(i, 1)" title="Move down"><ArrowDown class="w-4 h-4" /></button>
          <button :class="small" @click="removeStop(i)" title="Remove"><Trash2 class="w-4 h-4" /></button>
        </div>
        <button
          @click="addStop"
          :disabled="train.stops.length >= 40"
          class="flex items-center gap-1.5 text-sm font-semibold text-indigo-600 dark:text-indigo-400 cursor-pointer disabled:opacity-40"
        >
          <Plus class="w-4 h-4" /> Add a stop
        </button>
      </div>

      <div class="grid grid-cols-2 md:grid-cols-6 gap-4">
        <label class="space-y-1.5 text-xs font-semibold text-slate-600 dark:text-slate-400">
          <span>Seconds a short list stays</span>
          <input type="number" v-model.number="config.hold_sec" min="1" max="60" step="0.5" :class="input" />
        </label>
        <label class="space-y-1.5 text-xs font-semibold text-slate-600 dark:text-slate-400">
          <span>Seconds the BPM stays</span>
          <input type="number" v-model.number="config.bpm_sec" min="1" max="60" step="0.5" :class="input" />
        </label>
        <label class="space-y-1.5 text-xs font-semibold text-slate-600 dark:text-slate-400">
          <span>Scroll speed (px/s)</span>
          <input type="number" v-model.number="config.scroll_px_per_sec" min="30" max="3000" step="10" :class="input" />
        </label>
        <label v-for="c in colors" :key="c.key" class="space-y-1.5 text-xs font-semibold text-slate-600 dark:text-slate-400">
          <span>{{ c.label }}</span>
          <input type="color" v-model="config[c.key]" class="h-9 w-full rounded-lg cursor-pointer bg-transparent" />
        </label>
      </div>

      <p class="text-xs text-slate-500 dark:text-slate-400">
        The seat type is set for each train: which cars are non-reserved changes with the service and the season. The font is set in config.yaml.
      </p>
    </div>
  </div>
</template>
