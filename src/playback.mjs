// One session owns one track. Replaced audio elements and late IPC replies are ignored.
export function createPlayback(track, desktop, onStatus, onTime, createAudio = () => new Audio(), recent = {}) {
  const key = JSON.stringify([track.sourceScriptId, track.source, track.songmid, track.hash])
  let current
  let closed = false
  let timer
  let volume = 0.7
  let muted = false
  let position = 0

  function release() {
    clearTimeout(timer)
    const old = current
    current = null
    if (!old) return
    old.pause()
    old.removeAttribute('src')
    old.load()
  }

  async function load(start = 0) {
    release()
    onStatus('loading')
    const cached = start === 0 && recent.stream && recent.key === key && recent.until > Date.now()
    const stream = await (cached ? recent.stream : desktop.resolvePlayback(track, start).catch(() => null))
    if (closed) return
    if (!stream) {
      onStatus('error')
      return
    }
    const audio = createAudio()
    let paused = false
    current = audio
    audio.volume = volume
    audio.muted = muted
    const active = () => current === audio
    const fail = () => {
      if (!active()) return
      if (recent.stream === stream) recent.stream = null
      if (paused) {
        release()
        onStatus('error')
      } else void load(cached ? 0 : stream.next)
    }
    const buffering = () => {
      if (!active() || audio.paused) return
      clearTimeout(timer)
      timer = setTimeout(fail, 15000)
      onStatus('buffering')
    }
    const update = () => {
      if (!active()) return
      if (audio.readyState > 0) position = audio.currentTime
      onTime(position, Number.isFinite(audio.duration) ? audio.duration : 0)
    }
    audio.onloadedmetadata = () => {
      if (!active()) return
      if (position > 0 && position < audio.duration) audio.currentTime = position
      update()
    }
    audio.ontimeupdate = update
    audio.ondurationchange = () => { if (active()) onTime(position, Number.isFinite(audio.duration) ? audio.duration : 0) }
    audio.onplaying = () => {
      if (!active()) return
      paused = false
      if (!cached && recent.stream !== stream) Object.assign(recent, { key, stream, until: Date.now() + 60000 })
      clearTimeout(timer)
      onStatus('playing', stream.quality)
    }
    audio.onpause = () => {
      if (!active() || audio.ended || audio.error) return
      paused = true
      clearTimeout(timer)
      onStatus('paused', stream.quality)
    }
    audio.onended = () => {
      if (!active()) return
      clearTimeout(timer)
      onStatus('ended', stream.quality)
    }
    audio.onwaiting = buffering
    audio.onerror = fail
    audio.src = stream.url
    timer = setTimeout(fail, 15000)
    audio.play().catch(error => { if (error.name !== 'AbortError') fail() })
  }

  return {
    load,
    toggle() {
      if (!current) return
      if (!current.paused) current.pause()
      else {
        const audio = current
        audio.play().catch(error => {
          if (audio === current && error.name !== 'AbortError') audio.onerror()
        })
      }
    },
    seek(seconds) {
      if (!current || !Number.isFinite(current.duration)) return
      current.currentTime = Math.max(0, Math.min(seconds, current.duration))
    },
    setVolume(value, silent) {
      volume = value
      muted = silent
      if (current) {
        current.volume = volume
        current.muted = muted
      }
    },
    close() {
      closed = true
      release()
      desktop.stopPlayback()
    }
  }
}
