const test = require('node:test')
const assert = require('node:assert/strict')
const { createPlaybackResolver } = require('../electron/playback-service.cjs')

const song = {
  sourceScriptId: 'local', source: 'kg', songmid: '42', hash: 'normal',
  name: '测试', quality: 'flac', filePath: 'private', nasTaskId: 'private',
  types: [{ type: 'flac' }, { type: '320k', hash: 'high' }, { type: '128k', hash: 'normal' }]
}
const source = url => ({ resolve: async () => ({ success: true, result: { url } }) })

test('试听按音源能力选择音质，保留曲目标识，不传输队列状态或更改下载选项', async () => {
  let request
  let loaded = false
  const player = createPlaybackResolver(async id => {
    assert.equal(id, 'local')
    return {
      supportPlatform: { kg: { qualitys: ['128k', '320k'] } },
      async resolve(params) {
        request = params
        return { success: true, result: 'https://example.org/play' }
      }
    }
  }, async () => { loaded = true; return [] })
  const result = await player.resolve(song)
  assert.equal(result.url, 'https://example.org/play')
  assert.equal(request.info.type, '320k')
  assert.equal(request.info.musicInfo.hash, 'high')
  assert.equal(request.info.musicInfo.filePath, undefined)
  assert.equal(request.info.musicInfo.nasTaskId, undefined)
  assert.equal(song.quality, 'flac')
  assert.equal(song.hash, 'normal')
  assert.equal(loaded, false)
})

test('主源解析失败时使用备用源，音频无法播放时能从下一源继续', async () => {
  const player = createPlaybackResolver(async () => { throw new Error('init') }, async () => [
    source('file:///private'), source('https://example.org/expired'), source('https://example.org/audio')
  ])
  const first = await player.resolve(song)
  assert.equal(first.url, 'https://example.org/expired')
  const second = await player.resolve(song, first.next)
  assert.equal(second.url, 'https://example.org/audio')
  assert.equal(await player.resolve(song, second.next), null)
})

test('拒绝带账号的地址，音源报错不向界面暴露临时链接', async () => {
  const player = createPlaybackResolver(async () => source('https://user:pass@example.org/audio'), async () => [
    { resolve: async () => { throw new Error('https://example.org/audio?private') } }
  ])
  assert.equal(await player.resolve(song), null)
})

test('取消和快速切歌会结束旧解析，卡住的音源不会阻止下一首播放', async () => {
  let calls = 0
  const player = createPlaybackResolver(async () => ({
    resolve: () => ++calls < 3 ? new Promise(() => {}) : source('https://example.org/new').resolve()
  }), async () => [])
  const first = player.resolve(song)
  await new Promise(setImmediate)
  player.stop()
  assert.equal(await first, null)
  const second = player.resolve(song)
  await new Promise(setImmediate)
  const latest = await player.resolve({ ...song, songmid: '43' })
  assert.equal(await second, null)
  assert.equal(latest.url, 'https://example.org/new')
})

test('主源超时会转到支持当前平台的备用源', async () => {
  const player = createPlaybackResolver(async () => new Promise(() => {}), async () => [
    { ...source('https://example.org/other'), supportPlatform: { kw: {} } },
    { ...source('https://example.org/low'), supportPlatform: { kg: { qualitys: ['128k'] } } }
  ], 30)
  const result = await player.resolve(song)
  assert.equal(result.url, 'https://example.org/low')
  assert.equal(result.quality, '128k')
})

test('源声明支持 320k 但当前歌曲仅有 128k 能解析时，先试标准音质', async () => {
  const attempted = []
  const player = createPlaybackResolver(async () => ({
    async resolve({ info }) {
      attempted.push(info.type)
      if (info.type === '320k') return { success: false }
      assert.equal(info.musicInfo.hash, 'normal')
      return { success: true, result: 'https://example.org/low' }
    }
  }), async () => [])
  const result = await player.resolve(song)
  assert.deepEqual(attempted, ['320k', '128k'])
  assert.equal(result.quality, '128k')
})
