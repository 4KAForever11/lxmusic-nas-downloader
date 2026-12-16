import test from 'node:test'
import assert from 'node:assert/strict'
import { createPlayback } from '../src/playback.mjs'

function fakeAudio() {
  return {
    currentTime: 0, duration: 120, readyState: 1, paused: true,
    async play() { this.paused = false; this.onplaying() },
    pause() { this.paused = true; this.onpause() },
    removeAttribute() { delete this.src },
    load() {}
  }
}

test('关闭后迟到的解析结果不会创建播放器', async () => {
  let finish
  let created = false
  const playback = createPlayback({}, {
    resolvePlayback: () => new Promise(resolve => { finish = resolve }),
    stopPlayback() {}
  }, () => {}, () => {}, () => { created = true; return fakeAudio() })
  const load = playback.load()
  playback.close()
  finish({ url: 'https://example.org/late', next: 1 })
  await load
  assert.equal(created, false)
})

test('流中断后从下一源恢复原进度和音量，忽略旧音频事件', async () => {
  const media = []
  const attempts = []
  const states = []
  const playback = createPlayback({}, {
    async resolvePlayback(track, start) {
      attempts.push(start)
      return { url: `https://example.org/${start}`, quality: '320k', next: start + 1 }
    },
    stopPlayback() {}
  }, state => states.push(state), () => {}, () => {
    const audio = fakeAudio()
    media.push(audio)
    return audio
  })
  await playback.load()
  playback.setVolume(0.42, true)
  playback.seek(25)
  media[0].ontimeupdate()
  media[0].onerror()
  await new Promise(setImmediate)
  assert.equal(media[0].src, undefined)
  media[0].onended()
  media[0].onerror()
  media[1].onloadedmetadata()
  assert.deepEqual(attempts, [0, 1])
  assert.equal(media[1].currentTime, 25)
  assert.equal(media[1].volume, 0.42)
  assert.equal(media[1].muted, true)
  assert.equal(states.at(-1), 'playing')
  playback.toggle()
  assert.equal(states.at(-1), 'paused')
  playback.close()
  assert.equal(media[1].src, undefined)
})

test('浏览器拒绝播放且备用地址耗尽时，结束加载并显示可重试状态', async () => {
  const states = []
  const playback = createPlayback({}, {
    async resolvePlayback(track, start) {
      if (start > 0) return null
      return { url: 'https://example.org/broken', next: 1 }
    },
    stopPlayback() {}
  }, state => states.push(state), () => {}, () => ({
    ...fakeAudio(), async play() { throw new Error('unsupported') }
  }))
  await playback.load()
  await new Promise(setImmediate)
  assert.equal(states.at(-1), 'error')
  playback.close()
})

test('暂停期间音频流失效，不会因自动换源而突然出声', async () => {
  const states = []
  let calls = 0
  const audio = fakeAudio()
  const playback = createPlayback({}, {
    async resolvePlayback() { calls++; return { url: 'https://example.org/music', next: 1 } },
    stopPlayback() {}
  }, state => states.push(state), () => {}, () => audio)
  await playback.load()
  playback.toggle()
  audio.onerror()
  await new Promise(setImmediate)
  assert.equal(calls, 1)
  assert.equal(audio.paused, true)
  assert.equal(states.at(-1), 'error')
  playback.close()
})

test('刚播放的同一首歌可以跨列表复用地址，失效时重新从主源解析', async () => {
  const recent = {}
  const attempts = []
  const media = []
  const play = id => createPlayback({ id, source: 'kw', songmid: '2', sourceScriptId: 'local' }, {
    async resolvePlayback(_, start) {
      attempts.push(start)
      return { url: `https://example.org/${attempts.length}`, next: 1 }
    },
    stopPlayback() {}
  }, () => {}, () => {}, () => {
    const audio = fakeAudio()
    media.push(audio)
    return audio
  }, recent)
  const search = play('kw:2')
  await search.load()
  search.close()
  const queue = play('queue-id')
  await queue.load()
  assert.deepEqual(attempts, [0])
  media[1].onerror()
  await new Promise(setImmediate)
  assert.deepEqual(attempts, [0, 0])
  assert.equal(media[2].src, 'https://example.org/2')
  queue.close()
})
