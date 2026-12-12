const { parseHeader } = require('./source-meta.cjs')
const repository = '4KAForever11/lxmusic-nas-downloader'
const pattern = /^lx-music-source-v([1-9]\d*)\.js$/

function newestSource(items, commit) {
  if (!/^[a-f0-9]{40}$/.test(commit)) throw new Error('无法识别仓库提交。')
  const files = items.filter(item => ['file'].includes(item.contentType || item.type) && item.path === item.name)
    .map(item => ({ name: item.name, version: Number(pattern.exec(item.name)?.[1]) }))
    .filter(item => Number.isSafeInteger(item.version) && item.version > 0)
    .sort((a, b) => b.version - a.version)
  if (!files.length) throw new Error('仓库根目录没有 lx-music-source-vX.js 文件。')
  return { ...files[0], commit }
}

async function discoverSource(request) {
  const options = { cache: 'no-store', signal: AbortSignal.timeout(12000) }
  try {
    const response = await request('https://github.com/' + repository + '/tree/main', options)
    if (!response.ok) throw new Error('目录请求失败')
    const html = await response.text()
    for (const match of html.matchAll(/<script\b[^>]*type="application\/json"[^>]*>([\s\S]*?)<\/script>/g)) {
      const route = JSON.parse(match[1])?.payload?.codeViewTreeRoute
      if (route?.path === '/' && Array.isArray(route.tree?.items)) return newestSource(route.tree.items, route.refInfo?.currentOid)
    }
  } catch { /* 公开目录不可读时尝试仓库树接口。 */ }
  const response = await request('https://api.github.com/repos/' + repository + '/git/trees/main', {
    ...options, signal: AbortSignal.timeout(12000), headers: { Accept: 'application/vnd.github+json' }
  })
  if (!response.ok) throw new Error([403, 429].includes(response.status) ? '仓库目录暂不可用，GitHub 限制了备用请求，请稍后重试。' : '读取音源目录失败，HTTP ' + response.status)
  const data = await response.json()
  return newestSource(data.tree.map(item => ({ name: item.path, path: item.path, type: item.type === 'blob' ? 'file' : 'directory' })), data.sha)
}

async function fetchSource(request, source) {
  const response = await request('https://raw.githubusercontent.com/' + repository + '/' + source.commit + '/' + source.name, {
    cache: 'no-store', signal: AbortSignal.timeout(20000)
  })
  if (!response.ok || !response.body) throw new Error('下载音源失败，HTTP ' + response.status)
  const chunks = []
  let size = 0
  const reader = response.body.getReader()
  try {
    while (true) {
      const { done, value } = await reader.read()
      if (done) break
      size += value.length
      if (size > 5 * 1024 * 1024) throw new Error('音源文件超过 5 MB。')
      chunks.push(Buffer.from(value))
    }
  } finally { await reader.cancel().catch(() => {}) }
  const code = Buffer.concat(chunks).toString('utf8')
  if (!code.trim() || Number(parseHeader(code).version) !== source.version) throw new Error('音源内容版本与文件名不符，更新已停止。')
  return code
}

function createSourceUpdater({ request, currentVersion, save }) {
  let candidate
  let working = false
  return {
    async check() {
      if (working) throw new Error('音源更新处理中，请稍候。')
      working = true
      candidate = null
      try {
        candidate = await discoverSource(request)
        return { status: candidate.version > currentVersion() ? 'available' : 'current', version: candidate.version, name: candidate.name }
      } finally { working = false }
    },
    async update() {
      if (working) throw new Error('音源更新处理中，请稍候。')
      if (!candidate) throw new Error('请先检查音源更新。')
      working = true
      try {
        const code = await fetchSource(request, candidate)
        return save(code, candidate.version)
      } finally { working = false }
    }
  }
}

module.exports = { createSourceUpdater, newestSource, discoverSource, fetchSource }
