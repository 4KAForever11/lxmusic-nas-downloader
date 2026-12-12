const test = require('node:test')
const assert = require('node:assert/strict')
const { createSourceUpdater, newestSource, fetchSource } = require('../electron/source-update.cjs')
const commit = 'a'.repeat(40)
const item = name => ({ name, path: name, contentType: 'file' })
const directory = items => '<script type="application/json">' + JSON.stringify({
  payload: { codeViewTreeRoute: { path: '/', refInfo: { currentOid: commit }, tree: { items } } }
}) + '</script>'
const source = '/*\n * @name source\n * @version 10\n */\nthrow Error("must not execute")'

test('音源按数字排序并忽略目录、非标准名称和嵌套路径', () => {
  const files = ['lx-music-source-v9.js', 'lx-music-source-v10.js', 'lx-music-source-v10.js.bak', 'lx-music-source-vx.js', 'nested/lx-music-source-v20.js'].map(item)
  files.push({ ...item('lx-music-source-v30.js'), contentType: 'directory' })
  assert.deepEqual(newestSource(files, commit), { name: 'lx-music-source-v10.js', version: 10, commit })
})

test('公开目录更新固定提交中的脚本且不会执行脚本，支持失败重试和重复请求', async () => {
  let releaseDownload
  let downloads = 0
  let saves = 0
  let version = 9
  const updater = createSourceUpdater({
    currentVersion: () => version,
    request: async url => {
      if (url.endsWith('/tree/main')) return new Response(directory([item('lx-music-source-v10.js')]))
      assert.equal(url, 'https://raw.githubusercontent.com/4KAForever11/lxmusic-nas-downloader/' + commit + '/lx-music-source-v10.js')
      downloads++
      await new Promise(resolve => { releaseDownload = resolve })
      return new Response(source)
    },
    save: (code, n) => { assert.equal(code, source); version = n; saves++; return { version: n } }
  })
  assert.equal((await updater.check()).status, 'available')
  const running = updater.update()
  await assert.rejects(updater.update(), /处理中/)
  releaseDownload()
  assert.equal((await running).version, 10)
  assert.equal(downloads, 1)
  assert.equal(saves, 1)
  assert.equal((await updater.check()).status, 'current')
})

test('公开目录失败时使用 GitHub 树接口，限流会报告错误', async () => {
  const updater = createSourceUpdater({
    currentVersion: () => 9, save: () => assert.fail(),
    request: async url => url.includes('api.github.com')
      ? Response.json({ sha: commit, tree: [{ path: 'lx-music-source-v11.js', type: 'blob' }] })
      : new Response(null, { status: 503 })
  })
  assert.equal((await updater.check()).version, 11)
  const limited = createSourceUpdater({ currentVersion: () => 9, request: async () => new Response(null, { status: 429 }) })
  await assert.rejects(limited.check(), /限制/)
})

test('错误版本、HTML响应和超大文件不会被安装', async () => {
  for (const code of ['<html>not a script</html>', source.replace('@version 10', '@version 9'), 'x'.repeat(5 * 1024 * 1024 + 1)]) {
    await assert.rejects(fetchSource(async () => new Response(code), { commit, name: 'lx-music-source-v10.js', version: 10 }))
  }
})
