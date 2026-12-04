import React, { useState } from 'react'
import { ArrowUpRight, Disc3, Github, LoaderCircle, RefreshCw } from 'lucide-react'

export default function About({ version }) {
  const [result, setResult] = useState({ status: 'idle' })
  const [linkError, setLinkError] = useState('')
  const checking = result.status === 'checking'

  async function checkUpdate() {
    setResult({ status: 'checking' })
    try {
      setResult(await window.desktop.checkUpdate())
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
        <div><h2>洛雪音乐下载器</h2><p>搜索歌曲，将音乐收藏到电脑或飞牛 NAS。</p></div>
      </header>
      <div className="about-row">
        <div><h3>当前版本</h3><p>{version ? 'v' + version : '正在读取…'} · Windows</p></div>
        <button className="button button-primary" disabled={checking} onClick={checkUpdate}>
          {checking ? <LoaderCircle size={15} className="spin" /> : <RefreshCw size={15} />}
          {checking ? '检查中…' : '检查更新'}
        </button>
      </div>
      <div className="update-result" role="status" data-state={result.status}>
        {result.status === 'current' && '已是最新版本（GitHub 最新发行版 ' + result.tag + '）。'}
        {result.status === 'available' && '发现新版本 ' + result.tag + '，可前往发行版下载。'}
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
