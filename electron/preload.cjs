const { contextBridge, ipcRenderer } = require('electron')

contextBridge.exposeInMainWorld('desktop', {
  setWindowTheme: (theme) => ipcRenderer.send('window:theme', theme),
  getVersion: () => ipcRenderer.invoke('app:version'),
  openGithub: () => ipcRenderer.invoke('app:open-github'),
  openReleases: () => ipcRenderer.invoke('app:open-releases'),
  checkUpdate: () => ipcRenderer.invoke('app:check-update'),
  getUpdateState: () => ipcRenderer.invoke('app:update-state'),
  downloadUpdate: () => ipcRenderer.invoke('app:download-update'),
  installUpdate: () => ipcRenderer.invoke('app:install-update'),
  onUpdateState: callback => {
    const handler = (_event, state) => callback(state)
    ipcRenderer.on('app:update-state', handler)
    return () => ipcRenderer.removeListener('app:update-state', handler)
  },
  searchTracks: (params) => ipcRenderer.invoke('search:tracks', params),
  resolvePlayback: (track, start) => ipcRenderer.invoke('playback:resolve', track, start),
  stopPlayback: () => ipcRenderer.send('playback:stop'),
  loadDownloadLocation: () => ipcRenderer.invoke('downloads:location-load'),
  chooseDownloadLocation: () => ipcRenderer.invoke('downloads:location-choose'),
  startDownloads: (tracks, uploadToNas = false) => ipcRenderer.invoke('downloads:start', { tracks, uploadToNas }),
  cancelDownloads: (jobId) => ipcRenderer.invoke('downloads:cancel', jobId),
  onDownloadEvent: (callback) => {
    const handler = (_event, payload) => callback(payload)
    ipcRenderer.on('downloads:event', handler)
    return () => ipcRenderer.removeListener('downloads:event', handler)
  },
  loadFnosSettings: () => ipcRenderer.invoke('fnos:settings-load'),
  saveFnosSettings: (settings) => ipcRenderer.invoke('fnos:settings-save', settings),
  testFnosConnection: (settings) => ipcRenderer.invoke('fnos:connection-test', settings),
  listSources: () => ipcRenderer.invoke('sources:list'),
  checkSourceUpdate: () => ipcRenderer.invoke('sources:check-update'),
  downloadSourceUpdate: () => ipcRenderer.invoke('sources:download-update'),
  importSource: (targetId) => ipcRenderer.invoke('sources:import', targetId)
})
