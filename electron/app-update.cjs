const { createHash } = require('node:crypto')
const fs = require('node:fs')
const fsp = require('node:fs/promises')
const path = require('node:path')
const { Transform, Readable } = require('node:stream')
const { pipeline } = require('node:stream/promises')
const { spawn } = require('node:child_process')
const { once } = require('node:events')
const { checkLatestRelease } = require('./release-service.cjs')

async function downloadVerified(request, asset, file, progress) {
  const hash = createHash('sha256')
  let bytes = 0
  let percent = -1
  const response = await request(asset.url, { signal: AbortSignal.timeout(15 * 60 * 1000) })
  if (!response.ok || !response.body) throw new Error('下载更新失败，HTTP ' + response.status)
  try {
    await pipeline(Readable.fromWeb(response.body), new Transform({
      transform(chunk, encoding, done) {
        bytes += chunk.length
        if (bytes > asset.size) return done(new Error('更新文件大小不符。'))
        hash.update(chunk)
        const next = Math.floor(bytes * 100 / asset.size)
        if (percent !== next) {
          percent = next
          progress(percent)
        }
        done(null, chunk)
      }
    }), fs.createWriteStream(file, { flags: 'wx' }))
    if (bytes !== asset.size || hash.digest('hex') !== asset.hash) throw new Error('更新文件校验失败，请重新下载。')
  } catch (error) {
    await fsp.rm(file, { force: true })
    throw error
  }
}

function createUpdater({ version, request, mode, target, cache, helper, changed, busy, quit }) {
  let state = { status: 'idle' }
  let release
  let stage
  function set(next) {
    state = next
    changed(state)
    return state
  }
  return {
    snapshot: () => state,
    discardOnExit() {
      if (!stage || state.status === 'installing') return
      for (const file of ['update.exe', 'apply.exe']) {
        try { fs.unlinkSync(path.join(stage, file)) } catch { /* File may still be open. */ }
      }
      try { fs.rmdirSync(stage) } catch { /* A pending stream can hold the directory. */ }
    },
    async check() {
      if (['checking', 'downloading', 'ready', 'installing'].includes(state.status)) return state
      set({ status: 'checking' })
      release = await checkLatestRelease(version, request, mode)
      const { asset, ...publicResult } = release
      return set({ ...publicResult, installable: Boolean(asset) })
    },
    async download() {
      if (state.status !== 'available' || !release?.asset) return state
      const { tag, asset } = release
      const progress = percent => set({ status: 'downloading', tag, percent })
      progress(0)
      try {
        await fsp.mkdir(cache, { recursive: true })
        stage = await fsp.mkdtemp(path.join(cache, 'stage-'))
        await downloadVerified(request, asset, path.join(stage, 'update.exe'), progress)
        return set({ status: 'ready', tag })
      } catch (error) {
        if (stage) await fsp.rmdir(stage).catch(() => {})
        return set({ status: 'error', message: '无法下载更新：' + error.message })
      }
    },
    async install() {
      if (state.status !== 'ready') return state
      const { tag, asset } = release
      if (busy()) return set({ status: 'ready', tag, message: '请等待下载和 NAS 传输结束后再重启。' })
      set({ status: 'installing', tag })
      try {
        const runner = path.join(stage, 'apply.exe')
        await fsp.copyFile(helper, runner)
        const child = spawn(runner, [mode, String(process.pid), target, asset.hash], {
          cwd: stage, detached: true, stdio: 'ignore', windowsHide: true
        })
        await once(child, 'spawn')
        child.unref()
        quit()
        return state
      } catch (error) {
        return set({ status: 'ready', tag, message: '更新程序启动失败：' + error.message })
      }
    }
  }
}

module.exports = { createUpdater, downloadVerified }
