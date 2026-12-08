const test = require('node:test')
const assert = require('node:assert/strict')
const { projectUrl, checkLatestRelease } = require('../electron/release-service.cjs')

for (const type of ['Setup', 'Portable']) {
  test(type + ' uses release attachments when anonymous API requests are limited', async () => {
    const name = 'Luoxue-Music-0.7.4-' + type + '.exe'
    const url = projectUrl + '/releases/download/v0.7.4/' + name
    const asset = { name, browser_download_url: url, state: 'uploaded', size: 42, digest: 'sha256:' + '1'.repeat(64) }
    const calls = []
    const request = async address => {
      calls.push(address)
      if (address.includes('api.github.com')) return new Response(null, { status: 429 })
      return Response.json({ schema: 1, tag_name: 'v0.7.4', assets: [asset] })
    }
    assert.deepEqual(await checkLatestRelease('0.7.3', request, type), {
      status: 'available', tag: 'v0.7.4', asset: { url, size: 42, hash: '1'.repeat(64) }
    })
    assert.deepEqual(calls, [projectUrl + '/releases/latest/download/update.json'])
    asset.digest = ''
    assert.equal((await checkLatestRelease('0.7.3', request, type)).status, 'error')
    assert.equal((await checkLatestRelease('0.7.4', request, type)).status, 'current')
  })
}

test('compares stable release tags numerically, including builds ahead of GitHub', async () => {
  const request = async () => Response.json({ tag_name: 'v0.10.0' })
  for (const [current, status] of [['0.7.0', 'available'], ['0.10.0', 'current'], ['1.0.0', 'current']]) {
    assert.deepEqual(await checkLatestRelease(current, request), { status, tag: 'v0.10.0' })
  }
})

test('distinguishes an unavailable or malformed release from an up-to-date installation', async () => {
  for (const response of [new Response(null, { status: 403 }), Response.json({ tag_name: 'invalid' })]) {
    assert.equal((await checkLatestRelease('0.7.0', async () => response)).status, 'error')
  }
})
