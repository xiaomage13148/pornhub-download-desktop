export interface Settings {
    root: string
    engine: string
    ffmpeg: string
    quality: string
    proxy: string
    cookies: string
}

export interface Tools {
    engine: string | null
    ffmpeg: string | null
}

export interface Video {
    index: number
    id: string
    title: string
    duration: string
    uploader: string
    existing: string | null
}

export const states = {
    running: '下载中',
    queued: '等待中',
    paused: '已暂停',
    pausing: '正在暂停',
    canceling: '正在取消',
    done: '已完成',
    skipped: '已跳过',
    failed: '失败',
    canceled: '已取消',
}

export interface Job {
    key: number
    author: string
    dir: string
    video: Video
    status: keyof typeof states
    error: string
    created: number
    quality: string
}

export const done = (j: Job) => ['done', 'skipped'].includes(j.status)
export const active = (j: Job) => ['running', 'queued', 'pausing', 'canceling'].includes(j.status)
export const date = (seconds: number) =>
    new Date(seconds * 1000).toLocaleString('zh-CN', {
        month: '2-digit',
        day: '2-digit',
        hour: '2-digit',
        minute: '2-digit',
    })
