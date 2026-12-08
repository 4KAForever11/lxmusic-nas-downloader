const fs = require('node:fs')
const path = require('node:path')
const { createHash } = require('node:crypto')
const { projectUrl } = require('../electron/release-service.cjs')
const { version } = require('../package.json')

async function writeManifest(directory) {
  const assets = []
  for (const type of ['Setup', 'Portable']) {
    const name = 'Luoxue-Music-' + version + '-' + type + '.exe'
    const sha = createHash('sha256')
    let size = 0
    for await (const chunk of fs.createReadStream(path.join(directory, name))) {
      sha.update(chunk)
      size += chunk.length
    }
    if (!size) throw new Error(name + ' 文件为空')
    assets.push({ name, size, digest: 'sha256:' + sha.digest('hex'), state: 'uploaded',
      browser_download_url: projectUrl + '/releases/download/v' + version + '/' + name })
  }
  await fs.promises.writeFile(path.join(directory, 'update.json'), JSON.stringify({ schema: 1, tag_name: 'v' + version, assets }, null, 2) + '\n')
}

writeManifest(process.argv[2] || 'release').catch(error => { console.error(error.message); process.exitCode = 1 })
