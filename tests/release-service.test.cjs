const test = require('node:test')
const assert = require('node:assert/strict')
const { checkLatestRelease } = require('../electron/release-service.cjs')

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
