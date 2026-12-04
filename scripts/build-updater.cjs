const { execFileSync } = require('node:child_process')
const fs = require('node:fs')
const path = require('node:path')

const compiler = path.join(process.env.SystemRoot, 'Microsoft.NET', 'Framework', 'v4.0.30319', 'csc.exe')
const out = path.resolve('dist-native')
fs.mkdirSync(out, { recursive: true })
execFileSync(compiler, ['/nologo', '/codepage:65001', '/target:winexe', '/optimize+',
  '/reference:System.Windows.Forms.dll', '/out:' + path.join(out, 'apply.exe'), path.resolve('updater/ApplyUpdate.cs')], { stdio: 'inherit' })
