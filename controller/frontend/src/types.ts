export interface DisplayMetrics {
  id: string
  name: string
  target: string
  is_connected: boolean
  fps: number
  bitrate_kbps: number
  packets_sent: number
  bytes_sent: number
  frames_sent: number
  drops: number
  last_sent_at: string
}

export interface DisplayConfig {
  id: string
  name: string
  ip: string
  port: number
  width: number
  height: number
  crop_x: number
  crop_y: number
  bezel_padding_right: number
}

export interface AppConfig {
  server: {
    http_port: number
    default_stream_port: number
    ws_ping_interval_sec: number
  }
  canvas: {
    width: number
    height: number
    fps: number
  }
  displays: DisplayConfig[]
  media: {
    default_mode: string
    video_file: string
  }
}

export interface PipelineStatus {
  is_running: boolean
  active_mode: string
  video_file: string
  encoder?: 'vaapi' | 'vaapi-ffmpeg' | 'libx264'
  error?: string
}

export interface NDISourceItem {
  name: string
  stream_name: string | null
  host_name: string | null
}

export interface SceneStatus {
  active_source: string
  active_target: string
  next_source?: string
  next_target?: string
  transition: 'cut' | 'fade' | 'black'
  duration_ms: number
  in_transition: boolean
  progress: number
}

export interface AssetFile {
  name: string
  path: string
  size: number
}


/** A text in the three scripts the train display cycles through. */
export interface Localized {
  kanji: string
  hiragana: string
  english: string
}

export interface TrainConfig {
  car: string
  kind: Localized
  destination: Localized
  destination_suffix: Localized
  destination_prefix: Localized
  destination_code: string
  destination_number: string
  next_label: Localized
  station: Localized
  station_code: string
  station_number: string
  kind_color: string
  station_color: string
  destination_color: string
  toilet_car: string
  ticker: string
  cycle_sec: number
  font_path: string
  plmux_url: string
}

export interface Bilingual {
  ja: string
  en: string
}

export interface ShinkansenTrain {
  name: Bilingual
  number: string
  car: string
  seat: 'reserved' | 'non_reserved' | 'green'
  destination: Bilingual
  stops: Bilingual[]
}

export interface ShinkansenConfig {
  nozomi: ShinkansenTrain
  hikari: ShinkansenTrain
  kodama: ShinkansenTrain
  hold_sec: number
  bpm_sec: number
  scroll_px_per_sec: number
  car_color: string
  reserved_color: string
  non_reserved_color: string
  green_color: string
  stops_color: string
  line_color: string
  font_path: string
}

export interface JR313Station {
  ja: string
  en: string
  code: string
}

export interface JR313Config {
  kind: Bilingual
  stopping_en: string
  route: JR313Station[]
  position: number
  advance: boolean
  show_numbers: boolean
  stopped_sec: number
  next_sec: number
  bpm_sec: number
  scroll_cols_per_sec: number
  color: string
  layout: 'one' | 'each'
  font_path: string
}
