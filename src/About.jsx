import React, { useEffect, useState } from 'react'
import { ArrowUpRight, Disc3, Github, LoaderCircle, RefreshCw } from 'lucide-react'

export default function About({ version }) {
  const [result, setResult] = useState({ status: 'idle' })
  const [linkError, setLinkError] = useState('')
  const checking = result.status === 'checking'

  useEffect(() => {
    let pending = true
    const unsubscribe = window.desktop.onUpdateState(state => {
      pending = false
      setResult(state)
    })
    window.desktop.getUpdateState().then(state => { if (pending) setResult(state) })
    return () => { pending = false; unsubscribe() }
  }, [])

  async function runUpdate(action) {
    try {
      await action()
    } catch {
      setResult({ status: 'error', message: '检查更新失败，请重试。' })
    }
  }

  async function openLink(open) {
    setLinkError('')
    try {
      await open()
    } catch {
      setLinkError('未能打开默认浏览器。')
    }
  }

  return <section className="page-content about-page">
    <div className="page-heading"><h1>关于</h1></div>
    <article className="panel about-card">
      <header className="about-identity">
        <span className="about-symbol"><Disc3 size={42} /></span>
        <div><h2>洛雪音乐下载器</h2><p>搜索和在线试听歌曲，将音乐收藏到电脑或飞牛 NAS。</p></div>
      </header>
      <div className="about-row">
        <div><h3>当前版本</h3><p>{version ? 'v' + version : '正在读取…'} · Windows</p></div>
        {result.status === 'ready'
          ? <button className="button button-primary" onClick={() => runUpdate(window.desktop.installUpdate)}>重启并更新</button>
          : result.status === 'available' && result.installable
            ? <button className="button button-primary" onClick={() => runUpdate(window.desktop.downloadUpdate)}>下载更新</button>
            : <button className="button button-primary" disabled={checking || ['downloading', 'installing'].includes(result.status)} onClick={() => runUpdate(window.desktop.checkUpdate)}>
              {checking ? <LoaderCircle size={15} className="spin" /> : <RefreshCw size={15} />}
              {checking ? '检查中…' : result.status === 'downloading' ? '正在下载' : result.status === 'installing' ? '正在重启' : '检查更新'}
            </button>}
      </div>
      <div className="update-result" role="status" data-state={result.status}>
        {result.status === 'current' && '已是最新版本（GitHub 最新发行版 ' + result.tag + '）。'}
        {result.status === 'available' && ('发现新版本 ' + result.tag + (result.installable ? '。' : '，可前往发行版下载。'))}
        {result.status === 'downloading' && <>正在下载 {result.tag} · {result.percent}% <progress value={result.percent} max="100" /></>}
        {result.status === 'ready' && (result.message || result.tag + ' 已下载并校验。重启将清空当前队列。')}
        {result.status === 'installing' && '正在退出并安装更新…'}
        {result.status === 'error' && result.message}
      </div>
      <div className="about-row">
        <div><h3>项目主页</h3><p>4KAForever11 / lxmusic-nas-downloader</p></div>
        <button className="button button-secondary" onClick={() => openLink(window.desktop.openGithub)}><Github size={15} />GitHub</button>
      </div>
      <div className="about-row">
        <div><h3>发行版</h3><p>更新记录、Windows 安装包与便携版</p></div>
        <button className="button button-secondary" onClick={() => openLink(window.desktop.openReleases)}>打开发行版<ArrowUpRight size={15} /></button>
      </div>
      {linkError && <p role="alert">{linkError}</p>}
    </article>
  </section>
}
