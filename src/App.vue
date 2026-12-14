<script lang="ts" setup>
import {computed, onMounted, onUnmounted, ref, watch} from 'vue'
import {invoke} from '@tauri-apps/api/core'
import {
  ArrowUpRight,
  Check,
  ChevronRight,
  CircleAlert,
  CirclePlus,
  Download,
  FileDown,
  Film,
  Folder,
  FolderOpen,
  ListFilter,
  ListVideo,
  LoaderCircle,
  Pause,
  Play,
  RotateCw,
  Save,
  Search,
  Settings2,
  UserRound,
  UsersRound,
  X,
} from 'lucide-vue-next'
import Empty from './Empty.vue'
import {active, date, done, type Job, type Settings, states, type Tools, type Video} from './types'

const pages = [
  {name: '新建下载', icon: CirclePlus},
  {name: '下载任务', icon: ListVideo},
  {name: '作者管理', icon: UsersRound},
  {name: '系统设置', icon: Settings2},
]
const page = ref(0)
const config = ref<Settings>({root: '', cookies: '', engine: '', ffmpeg: '', proxy: '', quality: 'best'})
const draft = ref({...config.value})
const tools = ref<Tools>({engine: null, ffmpeg: null})
const ready = ref(false)
const jobs = ref<Job[]>([])
const progress = ref('')
const notice = ref('')
const toast = ref('')
const error = ref('')
let timeout: number

function say(text: string) {
  toast.value = text
  window.clearTimeout(timeout)
  timeout = window.setTimeout(() => (toast.value = ''), 3400)
}

async function attempt(fn: () => Promise<void>) {
  error.value = ''
  try {
    await fn()
  } catch (e) {
    error.value = String(e)
  }
}

async function load() {
  const [s, t] = await invoke<[Settings, Tools]>('settings')
  config.value = s
  draft.value = {...s}
  tools.value = t
  ready.value = true
}

async function refresh() {
  const [list, msg, warning] = await invoke<[Job[], string, string]>('snapshot')
  jobs.value = list
  progress.value = msg
  notice.value = warning
}

let poll: number
onMounted(() =>
    attempt(async () => {
      await load()
      await refresh()
      poll = window.setInterval(() => {
        if (jobs.value.some(active)) refresh().catch((e) => (error.value = String(e)))
      }, 700)
    }),
)
onUnmounted(() => {
  clearInterval(poll)
  clearTimeout(timeout)
})
const author = ref('')
const items = ref('1-5,10,15-20')
const count = ref(10)
const multi = ref(false)
const busy = ref(false)
const running = ref(false)
const destination = ref('')
const list = ref<Video[]>([])
const chosen = ref<string[]>([])
const checkable = computed(() => list.value.filter((v) => !v.existing).map((v) => v.id))
const selected = computed(() => new Set(chosen.value))
const all = computed(() => checkable.value.length > 0 && chosen.value.length === checkable.value.length)

function reset() {
  list.value = []
  chosen.value = []
  destination.value = ''
}

watch([author, items, count, multi], () => {
  reset()
  error.value = ''
})

function reuse(job: Job) {
  author.value = job.author
  reset()
  navigate(0)
}

function navigate(index: number) {
  page.value = index
  error.value = ''
}

function search() {
  if (busy.value) return
  navigate(0)
  reset()
  attempt(async () => {
    if (!author.value.trim()) throw '请填写作者名或主页链接'
    if (!multi.value && (!Number.isInteger(count.value) || count.value < 1 || count.value > 5000))
      throw '条数应为 1 到 5000 之间的整数'
    if (multi.value && !items.value.trim()) throw '请填写要解析的序号或区间'
    busy.value = true
    try {
      const [, dir, rows] = await invoke<[string, string, Video[]]>('preview', {
        author: author.value,
        items: multi.value ? items.value : '1-' + count.value,
      })
      destination.value = dir
      list.value = rows
      chosen.value = checkable.value
      if (page.value !== 0) say('列表已解析，请前往新建下载查看')
    } finally {
      busy.value = false
    }
  })
}

const tab = ref(0)

function enqueue() {
  if (!chosen.value.length || running.value) return
  attempt(async () => {
    running.value = true
    try {
      const n = await invoke<number>('enqueue', {ids: chosen.value})
      reset()
      tab.value = 0
      navigate(1)
      say('已将 ' + n + ' 项加入队列')
      await refresh()
    } finally {
      running.value = false
    }
  })
}

function control(j: Job, action: string) {
  attempt(async () => {
    await invoke('control', {key: j.key, action})
    await refresh()
  })
}

function folder(key = 0, exportFiles = false) {
  attempt(async () => {
    await invoke('folder', {key, exportFiles})
    if (exportFiles) say('JSON 和 CSV 已导出至作者目录')
  })
}

function choose(kind: keyof Settings) {
  attempt(async () => {
    const path = await invoke<string | null>('choose', {kind})
    if (!path) return
    draft.value[kind] = path
    if (kind === 'engine' && page.value === 0) {
      navigate(3)
      say('已选择下载引擎，请点击「保存设置」')
    }
  })
}

function openEngineReleases() {
  attempt(() => invoke<void>('open_engine_releases'))
}

function recheck() {
  attempt(async () => {
    const [, t] = await invoke<[Settings, Tools]>('settings')
    tools.value = t
    say('已重新检测已保存的工具路径')
  })
}

function save() {
  attempt(async () => {
    await invoke('save', {config: draft.value})
    reset()
    await load()
    say('设置已保存')
  })
}

const groups = computed(() => {
  const list = jobs.value.slice().reverse()
  return [
    {
      title: '全部',
      rows: list
          .slice()
          .sort((a, b) => priority(a) - priority(b) || (active(a) ? a.key - b.key : b.key - a.key)),
    },
    {title: '进行中', rows: jobs.value.filter(active)},
    {title: '已暂停', rows: list.filter((j) => j.status === 'paused')},
    {title: '已完成', rows: list.filter(done)},
    {title: '失败', rows: list.filter((j) => j.status === 'failed')},
  ]
})

function priority(j: Job) {
  return active(j) ? 0 : j.status === 'paused' ? 1 : 2
}

const term = ref('')
const authors = computed(() => {
  const map = new Map<string, { latest: Job; ids: Set<string>; pending: number }>()
  for (const j of jobs.value) {
    const entry = map.get(j.dir) ?? {latest: j, ids: new Set<string>(), pending: 0}
    entry.latest = j
    if (done(j)) entry.ids.add(j.video.id)
    if (active(j)) entry.pending++
    map.set(j.dir, entry)
  }
  return [...map.values()]
      .reverse()
      .filter((x) => x.latest.author.toLowerCase().includes(term.value.trim().toLowerCase()))
})
const fields = [
  {key: 'root', name: '下载根目录', hint: '自动为每位作者建立独立目录'},
  {key: 'cookies', name: 'Cookie 文件', hint: '可选，选择 Netscape 格式的本地文件'},
  {key: 'engine', name: 'yt-dlp.exe', hint: '留空自动检测'},
  {key: 'ffmpeg', name: 'ffmpeg.exe', hint: '留空自动检测'},
] as const
const pct = computed(() => Number(progress.value.match(/([\d.]+)%/)?.[1] || 0))
const dirty = computed(() => JSON.stringify(config.value) !== JSON.stringify(draft.value))
</script>

<template>
  <aside>
    <div class="brand">
      <svg aria-hidden="true" viewBox="0 0 36 36">
        <rect fill="#295ae6" height="36" rx="9" width="36"/>
        <rect fill="white" height="17" rx="4" width="22" x="7" y="7"/>
        <path d="M16 11 23 15.5 16 20Z" fill="#295ae6"/>
        <path d="M11 28H25" stroke="#9af1e4" stroke-linecap="round" stroke-width="3"/>
      </svg>
      <span>pornhub-download-desktop</span>
    </div>
    <nav aria-label="主导航">
      <button
          v-for="(p, i) of pages"
          :key="i"
          :aria-current="page === i ? 'page' : undefined"
          @click="navigate(i)"
      >
        <component :is="p.icon"/>
        {{ p.name }}
        <b v-if="i === 1 && groups[1].rows.length">{{ groups[1].rows.length }}</b>
        <i v-if="i === 3 && dirty" title="有未保存的设置"></i>
      </button>
    </nav>
    <footer>
      <button :title="tools.engine || '请在设置中指定 yt-dlp.exe'" class="health" @click="navigate(3)">
        <i :class="{ ok: tools.engine }"></i
        >{{ !ready ? '正在检测' : tools.engine ? '下载引擎就绪' : '未找到下载引擎' }}
        <ChevronRight/>
      </button>
      <small>v0.1.0</small>
    </footer>
  </aside>
  <main>
    <header>
      <h1>{{ pages[page].name }}</h1>
      <button v-if="page < 3" :title="config.root" class="plain" @click="folder()">
        <FolderOpen/>
        打开下载目录
      </button>
      <button v-else :disabled="!ready || busy || !dirty" class="primary" @click="save">
        <Save/>
        保存设置
      </button>
    </header>
    <div v-if="error || notice" class="alert" role="alert">
      <CircleAlert/>
      <div>{{ error || notice }}</div>
      <button aria-label="关闭提示" @click="error ? (error = '') : invoke('dismiss').then(refresh)">
        <X/>
      </button>
    </div>
    <section v-if="ready && !tools.engine && page === 0" class="card grow">
      <Empty
          title="设置下载引擎"
          hint="请从 yt-dlp 官方发布页下载 Windows 版 yt-dlp.exe，保存在固定目录。"
      >
        <div class="engine-actions">
          <button class="primary" @click="openEngineReleases">
            <ArrowUpRight/>打开官方发布页
          </button>
          <button @click="choose('engine')"><FolderOpen/>选择 yt-dlp.exe</button>
        </div>
        <small>已下载？选择文件后，在「系统设置」点击「保存设置」。</small>
        <button class="plain" @click="recheck"><RotateCw/>重新检测</button>
      </Empty>
    </section>
    <template v-else-if="page === 0">
      <form class="card setup" novalidate @submit.prevent="search">
        <label class="author"
        >作者名称或主页链接
          <span class="input"
          ><UserRound/><input
              v-model="author"
              :disabled="busy"
              autocomplete="off"
              placeholder="输入作者名，或粘贴作者主页链接"
          /></span>
        </label>
        <div class="ranges">
          <span>下载范围</span>
          <div class="row">
            <div class="switch">
              <button :aria-pressed="!multi" :disabled="busy" type="button" @click="multi = false">
                前 N 条
              </button
              >
              <button :aria-pressed="multi" :disabled="busy" type="button" @click="multi = true">
                指定序号
              </button>
            </div>
            <input
                v-if="multi"
                v-model="items"
                :disabled="busy"
                aria-label="指定序号"
                placeholder="1-5,10,20"
            />
            <input
                v-else
                v-model.number="count"
                :disabled="busy"
                aria-label="前几条"
                max="5000"
                min="1"
                type="number"
            />
          </div>
        </div>
        <button v-if="!busy" :disabled="!ready || !tools.engine" class="primary submit" type="submit">
          <Search/>
          解析列表
        </button>
        <button v-else class="submit" type="button" @click="invoke('cancel_preview')">
          <X/>
          停止解析
        </button>
        <div v-if="multi" class="help">序号从 1 开始，多个序号或区间用逗号分隔。例如 1-5,10,20</div>
      </form>
      <section class="card grow">
        <div class="bar">
          <h2>
            视频列表 <b v-if="list.length">{{ list.length }}</b>
          </h2>
          <small v-if="list.length">{{ list.length - checkable.length }} 项已存在</small>
          <small v-else>
            <ListFilter/>
            按主页顺序</small>
        </div>
        <Empty
            v-if="!list.length && !busy"
            hint="填写作者和下载范围，解析后即可勾选视频。"
            title="等待解析视频列表"
        />
        <div v-else-if="busy" class="empty" role="status">
          <LoaderCircle class="spin"/>
          正在获取作者主页和视频列表…
        </div>
        <div v-else class="scroll">
          <table>
            <thead>
            <tr>
              <th>
                <input
                    :checked="all"
                    :disabled="!checkable.length"
                    :indeterminate="!!chosen.length && !all"
                    aria-label="全选可下载项"
                    type="checkbox"
                    @change="chosen = all ? [] : checkable"
                />
              </th>
              <th>序号</th>
              <th>视频标题</th>
              <th>时长</th>
              <th>状态</th>
            </tr>
            </thead>
            <tbody>
            <tr v-for="v in list" :key="v.id" :class="{ chosen: selected.has(v.id) }">
              <td>
                <input
                    v-model="chosen"
                    :aria-label="v.title || v.id"
                    :disabled="!!v.existing"
                    :value="v.id"
                    type="checkbox"
                />
              </td>
              <td>{{ v.index || '—' }}</td>
              <td class="title">
                {{ v.title || v.id }}<small>{{ v.id }}</small>
              </td>
              <td>{{ v.duration || '—' }}</td>
              <td>
                  <span :class="{ good: v.existing }" :title="v.existing || ''">{{
                      v.existing ? '已存在' : '可下载'
                    }}</span>
              </td>
            </tr>
            </tbody>
          </table>
        </div>
        <div class="bottom">
          <button :title="destination || config.root" class="plain path" @click="navigate(3)">
            <Folder/>
            <span>{{ destination || config.root || '选择下载目录' }}</span
            >
            <ChevronRight/>
          </button>
          <small
          >已选 <strong>{{ chosen.length }}</strong> 项</small
          >
          <button :disabled="!chosen.length || running || busy" class="primary" @click="enqueue">
            <Download/>
            开始下载
          </button>
        </div>
      </section>
    </template>
    <section v-else-if="page === 1" class="card grow">
      <div class="tabs">
        <button v-for="(g, i) of groups" :key="i" :aria-pressed="tab === i" @click="tab = i">
          {{ g.title }} <span>{{ g.rows.length }}</span>
        </button>
      </div>
      <Empty
          v-if="!groups[tab].rows.length"
          :title="tab ? '没有符合条件的任务' : '还没有下载任务'"
          hint="在新建下载中解析列表，选择想保存的视频。"
      >
        <button @click="navigate(0)">
          <CirclePlus/>
          新建下载
        </button>
      </Empty
      >
      <div v-else class="scroll">
        <article v-for="j in groups[tab].rows" :key="j.key">
          <div class="symbol">
            <Film/>
          </div>
          <div class="detail">
            <strong>{{ j.video.title || j.video.id }}</strong>
            <small>{{ j.author }} · {{ j.video.duration || j.video.id }} · {{ date(j.created) }}</small>
            <template v-if="j.status === 'running'">
              <progress :value="pct || undefined" max="100"></progress>
              <small>{{
                  progress ? progress.replace(/\s*\|\s*([^|]+)\|\s*(.*)/, ' · $1 · 剩余 $2') : '正在准备下载…'
                }}</small>
            </template>
            <div v-if="j.error" class="reason">{{ j.error }}</div>
          </div>
          <span :class="j.status" class="status">{{ states[j.status] }}</span>
          <div class="actions">
            <button
                v-if="['running', 'queued'].includes(j.status)"
                aria-label="暂停"
                title="暂停"
                @click="control(j, 'pause')"
            >
              <Pause/>
            </button>
            <button v-if="j.status === 'paused'" aria-label="继续" title="继续" @click="control(j, 'resume')">
              <Play/>
            </button>
            <button
                v-if="['running', 'queued', 'paused'].includes(j.status)"
                aria-label="取消"
                title="取消"
                @click="control(j, 'cancel')"
            >
              <X/>
            </button>
            <button
                v-if="['failed', 'canceled'].includes(j.status)"
                title="重试"
                @click="control(j, 'resume')"
            >
              <RotateCw/>
              重试
            </button>
            <button v-if="done(j)" aria-label="打开所在目录" title="打开所在目录" @click="folder(j.key)">
              <FolderOpen/>
            </button>
          </div>
        </article>
      </div>
    </section>
    <section v-else-if="page === 2" class="card grow">
      <div class="bar">
        <h2>
          作者记录 <b>{{ authors.length }}</b>
        </h2>
        <label class="input filter"
        >
          <Search/>
          <input v-model="term" aria-label="搜索作者" placeholder="搜索作者"
          /></label>
      </div>
      <Empty
          v-if="!authors.length"
          :title="term ? '没有匹配的作者' : '还没有作者记录'"
          hint="加入下载队列后，作者和保存位置会自动出现在这里。"
      />
      <div v-else class="scroll">
        <article v-for="{ latest, ids, pending } in authors" :key="latest.dir">
          <div class="symbol">
            <UserRound/>
          </div>
          <div class="detail">
            <strong>{{ latest.author }}</strong>
            <small>已记录 {{ ids.size }} 项 · 进行中 {{ pending }} 项</small>
            <small>{{ latest.dir }}</small>
          </div>
          <div class="actions">
            <button aria-label="打开作者目录" title="打开作者目录" @click="folder(latest.key)">
              <FolderOpen/>
            </button>
            <button :disabled="!ids.size" title="导出 JSON 和 CSV" @click="folder(latest.key, true)">
              <FileDown/>
              导出
            </button>
            <button
                :disabled="busy"
                @click="reuse(latest)"
            >
              再次下载
              <ArrowUpRight/>
            </button>
          </div>
        </article>
      </div>
    </section>
    <div v-else class="scroll settings">
      <section class="card">
        <h2>下载偏好</h2>
        <div class="field">
          <label for="root">{{ fields[0].name }}</label>
          <div class="row">
            <input id="root" v-model.trim="draft.root"/>
            <button @click="choose('root')">
              <FolderOpen/>
              浏览
            </button>
          </div>
          <small>{{ fields[0].hint }}，更改后对新任务生效。</small>
        </div>
        <label
        >优先画质<select v-model="draft.quality">
          <option value="best">最佳可用画质</option>
          <option v-for="q of [1080, 720, 480]" :key="q" :value="String(q)">最高 {{ q }}p</option>
        </select></label
        >
      </section>
      <section class="card">
        <h2>网络与访问</h2>
        <div class="field">
          <label for="cookies">Cookie 文件</label>
          <div class="row">
            <input id="cookies" v-model.trim="draft.cookies" :placeholder="fields[1].hint"/>
            <button
                @click="choose('cookies')"
            >
              <FolderOpen/>
              浏览
            </button>
          </div>
          <small>仅保存文件路径，下载器使用临时副本。请使用自己的授权文件。</small>
        </div>
        <label
        >代理地址<input v-model.trim="draft.proxy" placeholder="可选，例如 http://127.0.0.1:7890"
        /></label>
      </section>
      <section class="card">
        <div class="row">
          <h2>本地工具</h2>
          <button class="plain" @click="recheck">
            <RotateCw/>
            重新检测
          </button>
        </div>
        <div v-for="f in fields.slice(2)" :key="f.key" class="field">
          <div class="row">
            <label :for="f.key">{{ f.name }}</label>
            <button v-if="f.key === 'engine'" class="plain" @click="openEngineReleases">
              <ArrowUpRight/>打开官方发布页
            </button>
          </div>
          <div class="row">
            <input :id="f.key" v-model.trim="draft[f.key]" :placeholder="f.hint"/>
            <button
                @click="choose(f.key)"
            >
              <FolderOpen/>
              浏览
            </button>
          </div>
          <small v-if="f.key === 'engine' || f.key === 'ffmpeg'" :class="tools[f.key] ? 'good' : 'reason'">
            {{
              tools[f.key]
                  ? '当前使用 ' + tools[f.key]
                  : f.key === 'engine'
                      ? '未检测到下载引擎'
                      : '未检测到 FFmpeg，将仅选择包含音频的视频流'
            }}
          </small>
        </div>
      </section>
    </div>
    <div v-if="toast" class="toast" role="status">
      <Check/>
      {{ toast }}
    </div>
  </main>
</template>
