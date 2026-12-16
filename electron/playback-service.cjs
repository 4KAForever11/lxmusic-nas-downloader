const { resolveMusicUrl } = require('./download-service.cjs')

const qualities = ['320k', '128k', 'flac', 'flac24bit']

async function streamFor(api, track, signal, timeout) {
  const { source, songmid, songId, strMediaMid, albumMid, name, singer, albumName, interval, types = [] } = track
  const platform = api.supportPlatform?.[source]
  if (api.supportPlatform && !platform) return null
  const supported = platform?.qualitys
  const available = qualities.filter(type => (!supported?.length || supported.includes(type)) &&
    (!types.length || types.some(item => item.type === type)))
  const deadline = Date.now() + timeout
  for (const quality of available) {
    const remaining = deadline - Date.now()
    if (signal.aborted || remaining <= 0) break
    const stream = await waitFor(async () => {
      const hash = types.find(item => item.type === quality)?.hash || track.hash
      const url = await resolveMusicUrl(api, {
        source, songmid, songId, strMediaMid, albumMid, name, singer, albumName, interval, types, hash, quality
      })
      const parsed = new URL(url)
      if (parsed.username || parsed.password || !['http:', 'https:'].includes(parsed.protocol)) return null
      return { url, quality }
    }, signal, remaining)
    if (stream) return stream
    // Only retry at a lower bitrate. Lossless is used when no MP3 option is listed.
    if (quality !== '320k' || !available.includes('128k')) break
  }
  return null
}

// Workers are shared with downloads. Cancel this wait without destroying a busy worker.
async function waitFor(task, signal, timeout) {
  let timer, cancel
  const stopped = new Promise(resolve => {
    cancel = () => resolve(null)
    timer = setTimeout(cancel, timeout)
    signal.addEventListener('abort', cancel, { once: true })
  })
  try {
    return await Promise.race([task(), stopped])
  } catch {
    return null
  } finally {
    clearTimeout(timer)
    signal.removeEventListener('abort', cancel)
  }
}

function createPlaybackResolver(getSourceApi, getFallbackSourceApis, timeout = 8000) {
  let active
  function stop() {
    active?.abort()
    active = null
  }

  async function resolve(track, start = 0) {
    stop()
    if (!track?.sourceScriptId || !track.songmid || !Number.isSafeInteger(start) || start < 0) return null
    active = new AbortController()
    const { signal } = active
    if (start === 0) {
      const primary = await waitFor(() => getSourceApi(track.sourceScriptId), signal, timeout)
      if (primary && !signal.aborted) {
        const stream = await streamFor(primary, track, signal, timeout)
        if (stream && !signal.aborted) return { ...stream, next: 1 }
      }
    }
    if (signal.aborted) return null
    const fallbacks = await waitFor(getFallbackSourceApis, signal, timeout)
    for (let i = Math.max(0, start - 1); i < (fallbacks?.length || 0) && !signal.aborted; i++) {
      const stream = await streamFor(fallbacks[i], track, signal, timeout)
      if (stream && !signal.aborted) return { ...stream, next: i + 2 }
    }
    return null
  }

  return { resolve, stop }
}

module.exports = { createPlaybackResolver }
