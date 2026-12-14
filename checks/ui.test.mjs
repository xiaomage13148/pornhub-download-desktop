import {test} from 'node:test'
import assert from 'node:assert/strict'
import {chromium} from 'playwright-core'
import {preview} from 'vite'

test('offline desktop navigation, selection and task actions', async (t) => {
    const server = await preview({preview: {host: '127.0.0.1', port: 0}, logLevel: 'error'})
    t.after(() => server.httpServer.close())
    const browser = await chromium.launch({channel: 'msedge', headless: true})
    t.after(() => browser.close())
    const page = await browser.newPage({viewport: {width: 1180, height: 804}, reducedMotion: 'reduce'})
    page.setDefaultTimeout(4200)
    const errors = []
    page.on('pageerror', (e) => errors.push(String(e)))
    await page.addInitScript(() => {
        let settings = {
            root: 'D:\\Downloads\\pornhub-download-desktop',
            engine: '',
            ffmpeg: '',
            cookies: '',
            proxy: '',
            quality: 'best',
        }
        const tools = {engine: null, ffmpeg: 'ffmpeg.exe'}
        let jobs = []
        const videos = ['山谷与河流', '月色 • 已下载', '风中的树影'].map((title, i) => ({
            id: 'sample' + i,
            title,
            index: i + 1,
            existing: i === 1 ? 'existing.mp4' : null,
            duration: '02:50',
            uploader: 'sample',
        }))
        window.__TAURI_INTERNALS__ = {
            invoke: async (cmd, data) => {
                switch (cmd) {
                    case 'open_engine_releases':
                        window.openedEngineReleases = true
                        return
                    case 'choose':
                        if (data.kind !== 'engine') throw 'Unexpected file type'
                        return 'D:\\Tools\\yt-dlp.exe'
                    case 'settings':
                        return [settings, tools]
                    case 'snapshot':
                        return [jobs.slice(), '28.1% | 1.5 MiB/s | 00:25', '']
                    case 'preview': {
                        if (data.items !== '1-3') throw '无效区间'
                        return [data.author, settings.root + '\\author_sample', videos]
                    }
                    case 'enqueue':
                        jobs = videos
                            .filter((v) => data.ids.includes(v.id))
                            .map((video, key) => ({
                                key: key + 1,
                                video,
                                status: 'running',
                                author: 'sample',
                                dir: settings.root,
                                quality: 'best',
                                created: 1785123000,
                            }))
                        return jobs.length
                    case 'control':
                        jobs[0].status = {pause: 'paused', resume: 'running', cancel: 'canceled'}[data.action]
                        return
                    case 'save':
                        settings = {...data.config}
                        tools.engine = settings.engine || null
                        return
                    default:
                        throw 'Unexpected command ' + cmd
                }
            },
        }
    })
    await page.goto(server.resolvedUrls.local[0])
    const btn = (name) => page.getByRole('button', {name, exact: true})
    const click = async (name) => btn(name).click()
    await page.getByText('设置下载引擎').waitFor()
    await page.screenshot({path: '.tools/engine.png'})
    for (const width of [840, 375, 1180]) {
        await page.setViewportSize({width, height: width === 840 ? 620 : 804})
        assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth))
    }
    await click('打开官方发布页')
    assert.ok(await page.evaluate(() => window.openedEngineReleases))
    await click('选择 yt-dlp.exe')
    assert.equal(await page.getByLabel('yt-dlp.exe', {exact: true}).inputValue(), 'D:\\Tools\\yt-dlp.exe')
    await click('保存设置')
    await page.getByText('下载引擎就绪').waitFor()
    await click('新建下载')
    assert.equal(await page.title(), 'pornhub-download-desktop')
    const brand = page.locator('.brand')
    assert.equal(await brand.innerText(), 'pornhub-download-desktop')
    await page.getByRole('status').waitFor({state: 'hidden', timeout: 6000})
    await page.mouse.move(0, 0)
    await page.screenshot({path: '.tools/home.png'})
    await click('解析列表')
    await page.getByText('请填写作者名或主页链接').waitFor()
    await page.getByPlaceholder('输入作者名，或粘贴作者主页链接').fill('sample')
    await click('指定序号')
    await page.getByRole('textbox', {name: '指定序号'}).fill('1-3')
    await click('解析列表')
    await page.getByText('风中的树影').waitFor()
    assert.equal(await page.locator('tbody input:checked').count(), 2)
    assert.equal(await page.locator('tbody input:disabled').count(), 1)
    await page.getByLabel('风中的树影').uncheck()
    await page.screenshot({path: '.tools/list.png'})
    await click('开始下载')
    await page.getByText('下载中', {exact: true}).waitFor()
    assert.equal(await page.locator('article').count(), 1)
    await click('暂停')
    await click('继续')
    await click('取消')
    await click('重试')
    await click('作者管理')
    await page.getByText('sample', {exact: true}).waitFor()
    await click('系统设置')
    await page.getByLabel('代理地址').fill('http://127.0.0.1:7890')
    await click('保存设置')
    await page.getByText('设置已保存').waitFor()
    await page.screenshot({path: '.tools/settings.png'})
    for (const [width, height] of [
        [840, 620],
        [375, 780],
        [1180, 804],
    ]) {
        await page.setViewportSize({width, height})
        if (await brand.isVisible()) {
            assert.ok(await brand.evaluate(el => el.scrollWidth <= el.clientWidth), 'brand overflow')
        }
        for (const title of ['新建下载', '下载任务', '作者管理', '系统设置']) {
            await page.locator('nav button').filter({hasText: title}).click()
            assert.equal(
                await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth),
                true,
                title + ' overflow at ' + width,
            )
        }
    }
    assert.deepEqual(errors, [])
})
