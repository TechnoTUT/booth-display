<script setup lang="ts">
import { ref, computed, onMounted } from 'vue'
import { Save, CheckCircle2, AlertTriangle, TramFront } from 'lucide-vue-next'
import type { JR313Config } from '../types'
import StopPicker from './StopPicker.vue'
import { tokaidoLine, kindPresets } from '../jr313'

const config = ref<JR313Config | null>(null)
const message = ref('')
const messageType = ref<'success' | 'error' | ''>('')
const saving = ref(false)

// The trip: from a station to another one on the line, in either direction,
// with the stops in between picked from the stations on the way.
const stations = tokaidoLine.stations
const fromIndex = ref(0)
const toIndex = ref(stations.length - 1)
const picked = ref<string[]>([])

const travel = computed(() => {
  const [a, b] = [fromIndex.value, toIndex.value]
  const slice = a <= b ? stations.slice(a, b + 1) : stations.slice(b, a + 1).reverse()
  return slice
})
const routeLabel = computed(() => `${travel.value[0]?.kanji} → ${travel.value[travel.value.length - 1]?.kanji}`)
const startOptions = computed(() => config.value?.route ?? [])

const stopPresets = [{ label: 'All stops', stops: 'all' as const }]

const input =
  'w-full bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800 rounded-lg px-2.5 py-1.5 text-sm text-slate-800 dark:text-slate-100 focus:outline-none focus:ring-1 focus:ring-[#C7000A]'

function show(type: 'success' | 'error', text: string) {
  messageType.value = type
  message.value = text
  if (type === 'success') setTimeout(() => (message.value = ''), 4000)
}

// Reads the trip back from a saved route, so that the form shows it.
function readRoute(c: JR313Config) {
  const index = (ja: string) => stations.findIndex((s) => s.kanji === ja)
  const first = index(c.route[0]?.ja ?? '')
  const last = index(c.route[c.route.length - 1]?.ja ?? '')
  if (first >= 0 && last >= 0 && first !== last) {
    fromIndex.value = first
    toIndex.value = last
    picked.value = c.route.slice(1).map((s) => s.ja)
  }
}

async function load() {
  try {
    const res = await fetch('/api/jr313')
    if (!res.ok) throw new Error(await res.text())
    config.value = await res.json()
    if (config.value) readRoute(config.value)
  } catch (e) {
    show('error', `Failed to load the 313 series display: ${e instanceof Error ? e.message : e}`)
  }
}

// Another trip: all stops of the new line section.
function newTrip() {
  picked.value = travel.value.slice(1).map((s) => s.kanji)
  setRoute(picked.value)
}

function setRoute(stops: string[]) {
  if (!config.value) return
  picked.value = stops
  const byName = new Map(stations.map((s) => [s.kanji, s]))
  const list = [travel.value[0], ...stops.map((k) => byName.get(k)).filter((s) => !!s)] as typeof stations
  config.value.route = list.map((s) => ({ ja: s.kanji, en: s.english, code: s.code + s.number }))
  config.value.position = Math.min(config.value.position, config.value.route.length - 1)
}

function applyKind(i: number) {
  const k = kindPresets[i]
  if (!config.value || !k) return
  config.value.kind = { ja: k.ja, en: k.en }
  config.value.stopping_en = k.stoppingEn
}

async function save() {
  if (!config.value) return
  saving.value = true
  try {
    const res = await fetch('/api/jr313', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(config.value)
    })
    if (!res.ok) throw new Error((await res.text()).trim())
    config.value = await res.json()
    show('success', '313 series display saved and applied.')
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
        <div class="p-2 rounded-lg bg-orange-500/10 text-orange-600 dark:text-orange-400">
          <TramFront class="w-5 h-5" />
        </div>
        <div>
          <h2 class="text-xs font-bold text-slate-500 dark:text-slate-400 uppercase tracking-wider mb-1">JR Central 313 Series Display</h2>
          <p class="text-sm text-slate-600 dark:text-slate-300">
            The LED above the doors announces a trip along the Tokaido Line, station by station, in Japanese and in English.
          </p>
        </div>
      </div>
      <button
        @click="save"
        :disabled="!config || saving"
        class="bg-[#C7000A] hover:bg-[#b00009] disabled:opacity-50 text-white font-semibold py-2 px-5 rounded-xl shadow-md shadow-[#C7000A]/20 transition flex items-center gap-2 text-sm cursor-pointer"
      >
        <Save class="w-4 h-4" />
        <span>Save & Apply 313 Series Display</span>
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

    <div v-if="config" class="space-y-6">
      <div class="grid grid-cols-2 md:grid-cols-4 gap-4">
        <label class="space-y-1.5 text-xs font-semibold text-slate-600 dark:text-slate-400">
          <span>Line</span>
          <select :class="input" disabled>
            <option>{{ tokaidoLine.name }} ({{ stations.length }})</option>
          </select>
        </label>
        <label class="space-y-1.5 text-xs font-semibold text-slate-600 dark:text-slate-400">
          <span>From</span>
          <select v-model.number="fromIndex" @change="newTrip" :class="input">
            <option v-for="(s, i) in stations" :key="i" :value="i">{{ s.code }}{{ s.number }} {{ s.kanji }}</option>
          </select>
        </label>
        <label class="space-y-1.5 text-xs font-semibold text-slate-600 dark:text-slate-400">
          <span>To (destination)</span>
          <select v-model.number="toIndex" @change="newTrip" :class="input">
            <option v-for="(s, i) in stations" :key="i" :value="i">{{ s.code }}{{ s.number }} {{ s.kanji }}</option>
          </select>
        </label>
        <label class="space-y-1.5 text-xs font-semibold text-slate-600 dark:text-slate-400">
          <span>Type of train</span>
          <select @change="applyKind(Number(($event.target as HTMLSelectElement).value))" :class="input">
            <option value="" disabled selected>{{ config.kind.ja }} / {{ config.kind.en }}</option>
            <option v-for="(k, i) in kindPresets" :key="k.label" :value="i">{{ k.label }}</option>
          </select>
        </label>
      </div>

      <div class="space-y-3">
        <h3 class="text-xs font-bold text-slate-500 dark:text-slate-400 uppercase tracking-wider">
          Stops: {{ routeLabel }} ({{ config.route.length }} stations)
        </h3>
        <StopPicker :stations="travel" :model-value="picked" :presets="stopPresets" @update:model-value="setRoute" />
      </div>

      <div class="grid grid-cols-2 md:grid-cols-8 gap-4">
        <label class="space-y-1.5 text-xs font-semibold text-slate-600 dark:text-slate-400 col-span-2">
          <span>Start at</span>
          <select v-model.number="config.position" :class="input">
            <option v-for="(s, i) in startOptions" :key="i" :value="i">{{ s.ja }}</option>
          </select>
        </label>
        <label class="flex items-center gap-2 text-sm text-slate-700 dark:text-slate-300 cursor-pointer pt-5">
          <input type="checkbox" v-model="config.advance" class="accent-[#C7000A]" />
          <span>Go on to the next station</span>
        </label>
        <label class="flex items-center gap-2 text-sm text-slate-700 dark:text-slate-300 cursor-pointer pt-5">
          <input type="checkbox" v-model="config.show_numbers" class="accent-[#C7000A]" />
          <span>Station numbers</span>
        </label>
        <label class="space-y-1.5 text-xs font-semibold text-slate-600 dark:text-slate-400 col-span-2">
          <span>Layout</span>
          <select v-model="config.layout" :class="input">
            <option value="one">One long display over all three</option>
            <option value="each">One display on each of the three</option>
          </select>
        </label>
        <label class="space-y-1.5 text-xs font-semibold text-slate-600 dark:text-slate-400">
          <span>LED color</span>
          <input type="color" v-model="config.color" class="h-9 w-full rounded-lg cursor-pointer bg-transparent" />
        </label>
      </div>

      <div class="grid grid-cols-2 md:grid-cols-4 gap-4">
        <label class="space-y-1.5 text-xs font-semibold text-slate-600 dark:text-slate-400">
          <span>Seconds the station stays</span>
          <input type="number" v-model.number="config.stopped_sec" min="1" max="60" step="0.5" :class="input" />
        </label>
        <label class="space-y-1.5 text-xs font-semibold text-slate-600 dark:text-slate-400">
          <span>Seconds "次は" stays</span>
          <input type="number" v-model.number="config.next_sec" min="1" max="60" step="0.5" :class="input" />
        </label>
        <label class="space-y-1.5 text-xs font-semibold text-slate-600 dark:text-slate-400">
          <span>Seconds the BPM stays</span>
          <input type="number" v-model.number="config.bpm_sec" min="1" max="60" step="0.5" :class="input" />
        </label>
        <label class="space-y-1.5 text-xs font-semibold text-slate-600 dark:text-slate-400">
          <span>Scroll speed (columns/s)</span>
          <input type="number" v-model.number="config.scroll_cols_per_sec" min="10" max="300" step="5" :class="input" />
        </label>
      </div>

      <p class="text-xs text-slate-500 dark:text-slate-400">
        The font is set in config.yaml. Changing the line section or the stops changes the trip; saving applies it.
      </p>
    </div>
  </div>
</template>
