const repository = '4KAForever11/lxmusic-nas-downloader'
const projectUrl = 'https://github.com/' + repository

function versionParts(tag) {
  if (typeof tag !== 'string' || !/^v?\d+\.\d+\.\d+$/.test(tag)) throw new Error('版本标签格式无法识别。')
  return tag.replace(/^v/, '').split('.').map(Number)
}

async function checkLatestRelease(currentVersion, request, packageType) {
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
    const { tag_name: tag, assets } = await response.json()
    const current = versionParts(currentVersion)
    const latest = versionParts(tag)
    const difference = latest.map((part, i) => part - current[i]).find(value => value !== 0)
    if (!(difference > 0)) return { status: 'current', tag }
    if (!packageType) return { status: 'available', tag }
    const name = 'Luoxue-Music-' + latest.join('.') + '-' + packageType + '.exe'
    const url = projectUrl + '/releases/download/' + tag + '/' + name
    const asset = assets?.find(item => item.name === name && item.browser_download_url === url && item.state === 'uploaded')
    if (!asset || !/^sha256:[0-9a-f]{64}$/i.test(asset.digest) || !Number.isSafeInteger(asset.size) || asset.size <= 0) {
      throw new Error('此发行版缺少可校验的对应安装文件，请打开发行版查看。')
    }
    return { status: 'available', tag, asset: { url, size: asset.size, hash: asset.digest.slice(7).toLowerCase() } }
  } catch (error) {
    const networkError = /timeout|timed out|aborted|fetch|net::|network/i.test(error.message)
    return { status: 'error', message: networkError ? '无法连接 GitHub，请检查网络后重试。' : error.message }
  }
}

module.exports = { projectUrl, checkLatestRelease }
