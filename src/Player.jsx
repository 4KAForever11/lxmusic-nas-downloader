import React, { useEffect, useMemo, useRef, useState } from 'react'
import { Disc3, LoaderCircle, Pause, Play, RotateCw, SkipBack, SkipForward, Volume1, Volume2, VolumeX, X } from 'lucide-react'
import { createPlayback } from './playback.mjs'

function sameSong(a, b) {
  return a?.source === b.source && a.songmid === b.songmid && a.hash === b.hash
}

export function usePlayer(queue, sourceId, sources) {
  const [selection, setSelection] = useState(null)
  const [state, setState] = useState({})
  const recent = useMemo(() => ({}), [sources])
  const control = useRef(null)
  const track = selection?.track
  const list = selection?.queue ? queue : selection?.list || []
  const index = list.findIndex(item => item.id === track?.id)

  function choose(item, rows, fromQueue) {
    const sourceScriptId = fromQueue ? item.sourceScriptId : sourceId
    setState({ status: 'loading' })
    setSelection({ track: { ...item, sourceScriptId }, list: fromQueue ? null : rows, queue: fromQueue })
  }

  function skip(step) {
    if (index >= 0 && list[index + step]) choose(list[index + step], list, selection.queue)
  }

  useEffect(() => {
    if (state.status === 'ended' && index >= 0 && list[index + 1]) skip(1)
  }, [state.status])

  function toggle() {
    if (state.status === 'loading') setSelection(null)
    else if (['error', 'ended'].includes(state.status)) choose(track, list, selection.queue)
    else control.current?.toggle()
  }

  function button(item, rows, fromQueue = false) {
    const script = fromQueue ? item.sourceScriptId : sourceId
    const active = sameSong(track, item) && track.sourceScriptId === script
    const status = active ? state.status : 'idle'
    const label = actionLabel(status)
    return <button type="button" className={`track-play${active ? ' current' : ''}`} disabled={!script}
      title={script ? label : '请先选择音乐源'} aria-label={`${label} ${item.name}`}
      onClick={() => active && !['error', 'ended'].includes(status) ? toggle() : choose(item, rows, fromQueue)}>
      <PlayIcon status={status} size={14} />
    </button>
  }

  return {
    selection, state, button, control, toggle, skip, recent,
    previous: index > 0, next: index >= 0 && index + 1 < list.length,
    close: () => setSelection(null),
    onStatus: (status, quality) => setState({ status, quality })
  }
}

function actionLabel(status) {
  return ({ playing: '暂停', buffering: '暂停', loading: '取消加载', paused: '继续播放', error: '重试播放', ended: '重新播放' })[status] || '试听'
}

function PlayIcon({ status, size }) {
  if (status === 'loading') return <LoaderCircle size={size} className="spin" />
  if (status === 'error') return <RotateCw size={size} />
  const Icon = ['playing', 'buffering'].includes(status) ? Pause : Play
  return <Icon size={size} fill="currentColor" />
}

function clock(time) {
  const seconds = Math.floor(time)
  return `${String(Math.floor(seconds / 60)).padStart(2, '0')}:${String(seconds % 60).padStart(2, '0')}`
}

function Slider({ label, value, max, step, text, onChange }) {
  return <input type="range" aria-label={label} aria-valuetext={text} disabled={!max}
    min="0" max={max || 1} step={step} value={value} onChange={event => onChange(Number(event.target.value))}
    style={{ '--fill': `${max ? Math.min(100, value * 100 / max) : 0}%` }} />
}

export function PlayerBar({ player }) {
  const { selection, state: { status, quality }, control, toggle, skip, previous, next, close, onStatus } = player
  const { track } = selection
  const [elapsed, setElapsed] = useState(0)
  const [duration, setDuration] = useState(0)
  const [volume, setVolume] = useState(() => {
    const saved = Number(localStorage.getItem('lxmusic-volume') ?? 0.7)
    return saved >= 0 && saved <= 1 ? saved : 0.7
  })
  const [muted, setMuted] = useState(false)

  useEffect(() => {
    setElapsed(0)
    setDuration(0)
    const session = createPlayback(track, window.desktop, onStatus, (time, total) => {
      setElapsed(time)
      setDuration(total)
    }, () => new Audio(), player.recent)
    control.current = session
    session.load()
    return () => {
      control.current = null
      session.close()
    }
  }, [selection])

  useEffect(() => {
    control.current?.setVolume(volume, muted)
    localStorage.setItem('lxmusic-volume', String(volume))
  }, [selection, volume, muted])

  const silent = muted || !volume
  const VolumeIcon = silent ? VolumeX : volume > 0.5 ? Volume2 : Volume1
  const label = actionLabel(status)
  const message = { loading: '正在解析…', buffering: '缓冲中…', error: '无法播放，请重试或更换音源', ended: '播放结束' }[status]
  return <section className="player" aria-label="在线音乐播放器" data-status={status}>
    <div className="player-info">
      <Disc3 size={34} strokeWidth={1.5} aria-hidden="true" />
      <div>
        <strong title={track.name}>{track.name}</strong>
        <span role="status" title={message || track.singer}>{message || `${track.singer || '未知歌手'} · ${quality || ''}`}</span>
      </div>
    </div>
    <div className="transport">
      <button className="icon-button" title="上一首" aria-label="上一首" disabled={!previous} onClick={() => skip(-1)}><SkipBack size={17} fill="currentColor" /></button>
      <button className="track-play current" title={label} aria-label={label} onClick={toggle}><PlayIcon status={status} size={18} /></button>
      <button className="icon-button" title="下一首" aria-label="下一首" disabled={!next} onClick={() => skip(1)}><SkipForward size={17} fill="currentColor" /></button>
    </div>
    <div className="timeline">
      <time>{clock(elapsed)}</time>
      <Slider label="播放进度" text={`${clock(elapsed)} / ${clock(duration)}`} value={elapsed}
        max={status === 'error' ? 0 : duration} step="0.1" onChange={time => { setElapsed(time); control.current?.seek(time) }} />
      <time>{duration ? clock(duration) : '--:--'}</time>
    </div>
    <div className="volume">
      <button className="icon-button" title={silent ? '取消静音' : '静音'} aria-label={silent ? '取消静音' : '静音'}
        onClick={() => { if (!volume) setVolume(0.7); setMuted(!silent) }}><VolumeIcon size={18} /></button>
      <Slider label="音量" text={`${Math.round((silent ? 0 : volume) * 100)}%`} value={silent ? 0 : volume}
        max={1} step="0.01" onChange={value => { setVolume(value); setMuted(false) }} />
    </div>
    <button className="icon-button" title="关闭播放器" aria-label="关闭播放器" onClick={close}><X size={17} /></button>
  </section>
}
