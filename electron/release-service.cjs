const repository = '4KAForever11/lxmusic-nas-downloader'
const projectUrl = 'https://github.com/' + repository

function versionParts(tag) {
  if (typeof tag !== 'string' || !/^v?\d+\.\d+\.\d+$/.test(tag)) throw new Error('版本标签格式无法识别。')
  return tag.replace(/^v/, '').split('.').map(Number)
}

async function checkLatestRelease(currentVersion, request) {
  try {
    const response = await request('https://api.github.com/repos/' + repository + '/releases/latest', {
      headers: { Accept: 'application/vnd.github+json' },
      cache: 'no-store',
      signal: AbortSignal.timeout(12000)
    })
    if (!response.ok) {
      if (response.status === 404) throw new Error('仓库暂无公开发行版。')
      if ([403, 429].includes(response.status)) throw new Error('GitHub 限制了本次请求，请稍后再试。')
      throw new Error('GitHub 返回 HTTP ' + response.status)
    }
    const { tag_name: tag } = await response.json()
    const current = versionParts(currentVersion)
    const latest = versionParts(tag)
    const difference = latest.map((part, i) => part - current[i]).find(value => value !== 0)
    return { status: difference > 0 ? 'available' : 'current', tag }
  } catch (error) {
    const networkError = /timeout|timed out|aborted|fetch|net::|network/i.test(error.message)
    return { status: 'error', message: networkError ? '无法连接 GitHub，请检查网络后重试。' : error.message }
  }
}

module.exports = { projectUrl, checkLatestRelease }
