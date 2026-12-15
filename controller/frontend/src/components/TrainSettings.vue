<script setup lang="ts">
import { ref, computed, onMounted } from 'vue'
import { Save, CheckCircle2, AlertTriangle, TrainFront } from 'lucide-vue-next'
import type { TrainConfig, Localized } from '../types'
import { kindPresets, routes, lineColors, stationLabel } from '../meitetsu'

const train = ref<TrainConfig | null>(null)
const message = ref('')
const messageType = ref<'success' | 'error' | ''>('')
const saving = ref(false)

type TextRow = { key: 'kind' | 'destination' | 'destination_suffix' | 'destination_prefix' | 'next_label' | 'station'; label: string }
const rows: TextRow[] = [
  { key: 'kind', label: 'Service type' },
  { key: 'destination', label: 'Destination' },
  { key: 'destination_suffix', label: 'Destination suffix (e.g. 行 / ゆき)' },
  { key: 'destination_prefix', label: 'Destination prefix (e.g. For)' },
  { key: 'next_label', label: 'Next label' },
  { key: 'station', label: 'Next station' }
]
const scripts: { key: keyof Localized; label: string }[] = [
  { key: 'kanji', label: 'Kanji' },
  { key: 'hiragana', label: 'Hiragana' },
  { key: 'english', label: 'English' }
]

const input =
  'w-full bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800 rounded-lg px-2.5 py-1.5 text-sm text-slate-800 dark:text-slate-100 focus:outline-none focus:ring-1 focus:ring-[#C7000A]'

async function load() {
  try {
    const res = await fetch('/api/train')
    if (!res.ok) throw new Error(await res.text())
    train.value = await res.json()
  } catch (e) {
    show('error', `Failed to load the train display: ${e instanceof Error ? e.message : e}`)
  }
}

function show(type: 'success' | 'error', text: string) {
  messageType.value = type
  message.value = text
  if (type === 'success') setTimeout(() => (message.value = ''), 4000)
}

async function save() {
  if (!train.value) return
  saving.value = true
  try {
    const res = await fetch('/api/train', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(train.value)
    })
    if (!res.ok) throw new Error((await res.text()).trim())
    train.value = await res.json()
    show('success', 'Train display saved and applied.')
  } catch (e) {
    show('error', e instanceof Error ? e.message : String(e))
  } finally {
    saving.value = false
  }
}

// Presets fill the form; nothing is saved until Save & Apply.
const kindChoice = ref('')
const routeId = ref(routes[0].id)
const destinationChoice = ref('')
const stationChoice = ref('')
const route = computed(() => routes.find((r) => r.id === routeId.value) ?? routes[0])

// Another line has other stations: the choices of the two stations start over.
function selectRoute() {
  destinationChoice.value = ''
  stationChoice.value = ''
}

function applyKind() {
  const p = kindPresets[Number(kindChoice.value)]
  if (!train.value || !p) return
  train.value.kind = { ...p.kind }
  train.value.kind_color = p.color
}

function applyDestination() {
  const p = route.value.stations[Number(destinationChoice.value)]
  if (!train.value || !p) return
  train.value.destination = { kanji: p.kanji, hiragana: p.hiragana, english: p.english }
  train.value.destination_code = p.code
  train.value.destination_number = p.number
  train.value.destination_color = lineColors[p.code] ?? train.value.destination_color
}

function applyStation() {
  const p = route.value.stations[Number(stationChoice.value)]
  if (!train.value || !p) return
  train.value.station = { kanji: p.kanji, hiragana: p.hiragana, english: p.english }
  train.value.station_code = p.code
  train.value.station_number = p.number
  train.value.station_color = lineColors[p.code] ?? train.value.station_color
}

onMounted(load)
</script>

<template>
  <div class="bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 rounded-2xl p-6 shadow-sm space-y-6">
    <div class="flex items-center justify-between gap-4">
      <div class="flex items-center gap-2.5">
        <div class="p-2 rounded-lg bg-red-500/10 text-red-600 dark:text-red-400">
          <TrainFront class="w-5 h-5" />
        </div>
        <div>
          <h2 class="text-xs font-bold text-slate-500 dark:text-slate-400 uppercase tracking-wider mb-1">Meitetsu Display</h2>
          <p class="text-sm text-slate-600 dark:text-slate-300">
            The sign shows the kanji, hiragana and English texts in turn. A script left empty shows the kanji.
          </p>
        </div>
      </div>
      <button
        @click="save"
        :disabled="!train || saving"
        class="bg-[#C7000A] hover:bg-[#b00009] disabled:opacity-50 text-white font-semibold py-2 px-5 rounded-xl shadow-md shadow-[#C7000A]/20 transition flex items-center gap-2 text-sm cursor-pointer"
      >
        <Save class="w-4 h-4" />
        <span>Save & Apply Meitetsu Display</span>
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

    <div v-if="train" class="space-y-6">
      <div class="grid grid-cols-1 md:grid-cols-4 gap-4">
        <label class="space-y-1.5 text-xs font-semibold text-slate-600 dark:text-slate-400">
          <span>Line (the stations below)</span>
          <select v-model="routeId" @change="selectRoute" :class="input">
            <option v-for="r in routes" :key="r.id" :value="r.id">{{ r.name }} ({{ r.stations.length }})</option>
          </select>
        </label>
        <label class="space-y-1.5 text-xs font-semibold text-slate-600 dark:text-slate-400">
          <span>Service type preset</span>
          <select v-model="kindChoice" @change="applyKind" :class="input">
            <option value="" disabled>Choose…</option>
            <option v-for="(p, i) in kindPresets" :key="p.label" :value="String(i)">{{ p.label }}</option>
          </select>
        </label>
        <label class="space-y-1.5 text-xs font-semibold text-slate-600 dark:text-slate-400">
          <span>Destination preset</span>
          <select v-model="destinationChoice" @change="applyDestination" :class="input">
            <option value="" disabled>Choose…</option>
            <option v-for="(p, i) in route.stations" :key="i" :value="String(i)">{{ stationLabel(p) }}</option>
          </select>
        </label>
        <label class="space-y-1.5 text-xs font-semibold text-slate-600 dark:text-slate-400">
          <span>Next station preset</span>
          <select v-model="stationChoice" @change="applyStation" :class="input">
            <option value="" disabled>Choose…</option>
            <option v-for="(p, i) in route.stations" :key="i" :value="String(i)">{{ stationLabel(p) }}</option>
          </select>
        </label>
      </div>

      <div class="overflow-x-auto border border-slate-200 dark:border-slate-800 rounded-xl">
        <table class="w-full text-left text-xs border-collapse">
          <thead>
            <tr class="bg-slate-50 dark:bg-slate-950 border-b border-slate-200 dark:border-slate-800 text-slate-600 dark:text-slate-400 font-semibold uppercase tracking-wider">
              <th class="py-3 px-4">Text</th>
              <th v-for="s in scripts" :key="s.key" class="py-3 px-4">{{ s.label }}</th>
            </tr>
          </thead>
          <tbody class="divide-y divide-slate-100 dark:divide-slate-800">
            <tr v-for="row in rows" :key="row.key">
              <td class="py-3 px-4 font-semibold text-slate-700 dark:text-slate-300 whitespace-nowrap">{{ row.label }}</td>
              <td v-for="s in scripts" :key="s.key" class="py-3 px-4">
                <input type="text" v-model="train[row.key][s.key]" maxlength="64" :class="input" />
              </td>
            </tr>
          </tbody>
        </table>
      </div>

      <div class="grid grid-cols-2 md:grid-cols-5 gap-4">
        <label class="space-y-1.5 text-xs font-semibold text-slate-600 dark:text-slate-400">
          <span>Car number</span>
          <input type="text" v-model="train.car" maxlength="8" :class="input" />
        </label>
        <label class="space-y-1.5 text-xs font-semibold text-slate-600 dark:text-slate-400">
          <span>Station code</span>
          <input type="text" v-model="train.station_code" maxlength="8" :class="input" />
        </label>
        <label class="space-y-1.5 text-xs font-semibold text-slate-600 dark:text-slate-400">
          <span>Station number</span>
          <input type="text" v-model="train.station_number" maxlength="8" :class="input" />
        </label>
        <label class="space-y-1.5 text-xs font-semibold text-slate-600 dark:text-slate-400">
          <span>Seconds per script</span>
          <input type="number" v-model.number="train.cycle_sec" min="1" max="60" step="0.5" :class="input" />
        </label>
        <label class="space-y-1.5 text-xs font-semibold text-slate-600 dark:text-slate-400">
          <span>Toilet car (blank hides it)</span>
          <input type="text" v-model="train.toilet_car" maxlength="8" :class="input" />
        </label>
        <label class="space-y-1.5 text-xs font-semibold text-slate-600 dark:text-slate-400">
          <span>Destination code</span>
          <input type="text" v-model="train.destination_code" maxlength="8" placeholder="NH" :class="input" />
        </label>
        <label class="space-y-1.5 text-xs font-semibold text-slate-600 dark:text-slate-400">
          <span>Destination number</span>
          <input type="text" v-model="train.destination_number" maxlength="8" placeholder="01" :class="input" />
        </label>
        <label class="space-y-1.5 text-xs font-semibold text-slate-600 dark:text-slate-400">
          <span>Service type color</span>
          <input type="color" v-model="train.kind_color" class="h-9 w-full rounded-lg cursor-pointer bg-transparent" />
        </label>
        <label class="space-y-1.5 text-xs font-semibold text-slate-600 dark:text-slate-400">
          <span>Station badge color</span>
          <input type="color" v-model="train.station_color" class="h-9 w-full rounded-lg cursor-pointer bg-transparent" />
        </label>
        <label class="space-y-1.5 text-xs font-semibold text-slate-600 dark:text-slate-400">
          <span>Destination badge color</span>
          <input type="color" v-model="train.destination_color" class="h-9 w-full rounded-lg cursor-pointer bg-transparent" />
        </label>
        <label class="space-y-1.5 text-xs font-semibold text-slate-600 dark:text-slate-400 col-span-2 md:col-span-5">
          <span>Scrolling English text</span>
          <input type="text" v-model="train.ticker" maxlength="200" :class="input" />
        </label>
      </div>

      <p class="text-xs text-slate-500 dark:text-slate-400">
        The BPM comes from plmux ({{ train.plmux_url || 'not set: shows ---' }}). The font and the plmux URL are set in config.yaml.
      </p>
    </div>
  </div>
</template>
