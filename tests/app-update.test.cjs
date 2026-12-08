const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
const path = require('node:path')
const os = require('node:os')
const { createHash } = require('node:crypto')
const { createUpdater } = require('../electron/app-update.cjs')
const { projectUrl } = require('../electron/release-service.cjs')

for (const mode of ['Setup', 'Portable']) {
  test(mode + ' selects its release asset, verifies bytes and blocks restart during a job', async t => {
    const cache = await fs.mkdtemp(path.join(os.tmpdir(), 'lx-update-test-'))
    t.after(() => fs.rm(cache, { recursive: true, force: true }))
    const data = Buffer.from('package content')
    const digest = 'sha256:' + createHash('sha256').update(data).digest('hex')
    const assets = ['Setup', 'Portable'].map(kind => {
      const name = 'Luoxue-Music-0.8.0-' + kind + '.exe'
      return { name, state: 'uploaded', digest, size: data.length, browser_download_url: projectUrl + '/releases/download/v0.8.0/' + name }
    })
    let failure = 'interrupted'
    let downloads = 0
    const updater = createUpdater({ version: '0.7.2', mode, cache, busy: () => true,
      changed: () => {}, quit: () => assert.fail('should not exit'),
      request: async url => {
        if (url.endsWith('/update.json')) return new Response(null, { status: 404 })
        if (url.endsWith('/latest')) return Response.json({ tag_name: 'v0.8.0', assets })
        assert.ok(url.endsWith('-' + mode + '.exe'))
        downloads++
        if (failure === 'interrupted') return new Response(data.subarray(0, 3))
        if (failure === 'corrupt') return new Response(Buffer.alloc(data.length))
        return new Response(data)
      }
    })
    for (failure of ['interrupted', 'corrupt', 'none']) {
      assert.equal((await updater.check()).status, 'available')
      const [outcome] = await Promise.all([updater.download(), updater.download()])
      assert.equal(outcome.status, failure === 'none' ? 'ready' : 'error')
      if (failure !== 'none') assert.deepEqual(await fs.readdir(cache), [])
    }
    assert.equal(downloads, 3)
    assert.match((await updater.install()).message, /等待下载/)
    updater.discardOnExit()
    assert.deepEqual(await fs.readdir(cache), [])
  })
}
