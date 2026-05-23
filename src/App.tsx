import { useState, useEffect, useCallback, useRef } from 'react'
import { invoke } from '@tauri-apps/api/core'
import type { Plataforma, Juego, Rom, Fuente, DownloadInfo, Imagen, Aria2Status, IntegrityResult } from './types'

function formatBytes(bytes: number): string {
  const units = ['B', 'KB', 'MB', 'GB', 'TB']
  let size = bytes
  let unit = 0
  while (size >= 1024 && unit < units.length - 1) {
    size /= 1024
    unit++
  }
  return `${size.toFixed(1)} ${units[unit]}`
}

function App() {
  const [plataformas, setPlataformas] = useState<Plataforma[]>([])
  const [juegos, setJuegos] = useState<Juego[]>([])
  const [selectedPlatform, setSelectedPlatform] = useState<number | null>(null)
  const [search, setSearch] = useState('')
  const [selectedGame, setSelectedGame] = useState<number | null>(null)
  const [gameDetail, setGameDetail] = useState<[Juego, Rom[]] | null>(null)
  const [fuentesPorRom, setFuentesPorRom] = useState<Record<number, Fuente[]>>({})
  const [imagenes, setImagenes] = useState<Imagen[]>([])
  const [downloads, setDownloads] = useState<DownloadInfo[]>([])
  const [showDownloads, setShowDownloads] = useState(false)
  const [aria2Status, setAria2Status] = useState<Aria2Status | null>(null)
  const [downloadError, setDownloadError] = useState('')
  const [integrityResults, setIntegrityResults] = useState<Record<string, IntegrityResult>>({})
  const [verifying, setVerifying] = useState<Record<string, boolean>>({})
  const pollRef = useRef<ReturnType<typeof setInterval> | null>(null)
  const aria2PollRef = useRef<ReturnType<typeof setInterval> | null>(null)
  const searchTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null)

  useEffect(() => {
    invoke<Plataforma[]>('get_plataformas').then(setPlataformas)
    checkAria2()
  }, [])

  const checkAria2 = async () => {
    const status = await invoke<Aria2Status>('check_aria2')
    setAria2Status(status)
  }

  useEffect(() => {
    aria2PollRef.current = setInterval(checkAria2, 10000)
    return () => {
      if (aria2PollRef.current) clearInterval(aria2PollRef.current)
    }
  }, [])

  const loadJuegos = useCallback(async (platformId: number | null, query: string) => {
    const result = await invoke<Juego[]>('get_juegos', {
      plataformaId: platformId,
      busqueda: query || null,
    })
    setJuegos(result)
  }, [])

  useEffect(() => {
    if (searchTimerRef.current) clearTimeout(searchTimerRef.current)
    searchTimerRef.current = setTimeout(() => {
      loadJuegos(selectedPlatform, search)
    }, 50)
    return () => {
      if (searchTimerRef.current) clearTimeout(searchTimerRef.current)
    }
  }, [selectedPlatform, search, loadJuegos])

  const pollDownloads = useCallback(async () => {
    try {
      const active = await invoke<DownloadInfo[]>('get_active_downloads')
      const updated = await Promise.all(
        active.map(async (d) => {
          try {
            return await invoke<DownloadInfo>('get_download_status', { gid: d.gid })
          } catch {
            return d
          }
        })
      )
      setDownloads(updated)
      if (updated.some((d) => d.status === 'active' || d.status === 'waiting')) {
        setShowDownloads(true)
      }
      if (updated.length === 0) {
        setDownloadError('')
      }
    } catch {
    }
  }, [])

  useEffect(() => {
    pollRef.current = setInterval(pollDownloads, 1500)
    pollDownloads()
    return () => {
      if (pollRef.current) clearInterval(pollRef.current)
    }
  }, [pollDownloads])

  const handleSelectGame = async (id: number) => {
    setSelectedGame(id)
    const detail = await invoke<[Juego, Rom[]]>('get_juego_detalle', { juegoId: id })
    setGameDetail(detail)
    setDownloadError('')

    const [fuentesResults, imgs] = await Promise.all([
      Promise.all(
        detail[1].map(rom =>
          invoke<Fuente[]>('get_fuentes', { romId: rom.id })
            .then(f => ({ romId: rom.id, fuentes: f }))
        )
      ),
      invoke<Imagen[]>('get_imagenes', { juegoId: id }),
    ])
    const map: Record<number, Fuente[]> = {}
    for (const r of fuentesResults) {
      map[r.romId] = r.fuentes
    }
    setFuentesPorRom(map)
    setImagenes(imgs)
  }

  const handleSelectPlatform = (id: number | null) => {
    setSelectedPlatform(id)
    setSelectedGame(null)
    setGameDetail(null)
  }

  const handleDownload = async (url: string, filename: string) => {
    if (!aria2Status?.running) {
      setDownloadError('aria2c no está funcionando. Asegúrate de tenerlo instalado: sudo pacman -S aria2')
      return
    }
    setDownloadError('')
    try {
      await invoke<string>('start_download', { url, filename })
      setShowDownloads(true)
      pollDownloads()
    } catch (e) {
      setDownloadError(String(e))
    }
  }

  const handlePause = async (gid: string) => {
    try { await invoke('pause_download', { gid }) } catch {}
  }

  const handleResume = async (gid: string) => {
    try { await invoke('resume_download', { gid }) } catch {}
  }

  const handleCancel = async (gid: string) => {
    try {
      await invoke('cancel_download', { gid })
      setDownloads((prev) => prev.filter((d) => d.gid !== gid))
    } catch {}
  }

  const handleVerify = async (gid: string, filename: string, expectedMd5?: string) => {
    setVerifying((prev) => ({ ...prev, [gid]: true }))
    try {
      const result = await invoke<IntegrityResult>('verify_integrity', {
        path: filename,
        expectedMd5: expectedMd5 || null,
      })
      setIntegrityResults((prev) => ({ ...prev, [gid]: result }))
    } catch (e) {
      setIntegrityResults((prev) => ({
        ...prev,
        [gid]: { md5: '', sha1: '', sha256: '', file_exists: false, matches_expected: null } as IntegrityResult,
      }))
    } finally {
      setVerifying((prev) => ({ ...prev, [gid]: false }))
    }
  }

  const statusIcon = aria2Status?.running
    ? '🟢'
    : aria2Status === null ? '🟡' : '🔴'

  const statusText = aria2Status?.running
    ? `aria2c ${aria2Status.version}`
    : aria2Status?.error || 'Conectando...'

  return (
    <div className="app">
      <header className="header">
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
          <div>
            <h1 className="logo">Ultimate Packager</h1>
            <p className="subtitle">Catálogo de preservación digital</p>
          </div>
          <div style={{ display: 'flex', gap: 10, alignItems: 'center' }}>
            <span className="aria2-status" title={statusText}>
              {statusIcon} {aria2Status?.running ? 'Conectado' : 'Desconectado'}
            </span>
            <button
              className="downloads-toggle"
              onClick={() => setShowDownloads(!showDownloads)}
            >
              📥 {downloads.length > 0 ? `(${downloads.length})` : ''}
            </button>
          </div>
        </div>
      </header>

      <div className="layout" style={showDownloads ? { height: 'calc(100vh - 220px)' } : {}}>
        <aside className="sidebar">
          <h3>Plataformas</h3>
          <ul>
            <li>
              <button
                className={`platform-btn ${selectedPlatform === null ? 'active' : ''}`}
                onClick={() => handleSelectPlatform(null)}
              >
                Todas
              </button>
            </li>
            {plataformas.map((p) => (
              <li key={p.id}>
                <button
                  className={`platform-btn ${selectedPlatform === p.id ? 'active' : ''}`}
                  onClick={() => handleSelectPlatform(p.id)}
                >
                  <span className="platform-name">{p.nombre}</span>
                  <span className="platform-year">{p.anio_lanzamiento}</span>
                </button>
              </li>
            ))}
          </ul>
        </aside>

        <main className="main">
          {selectedGame && gameDetail ? (
            <div className="game-detail">
              <button className="back-btn" onClick={() => { setSelectedGame(null); setGameDetail(null) }}>
                ← Volver al catálogo
              </button>

              {imagenes.length > 0 && (
                <div className="game-images">
                  {imagenes.map((img) => (
                    <div key={img.id} className="game-image-card">
                      <img
                        src={img.url}
                        alt={img.descripcion}
                        className="game-cover"
                        onError={(e) => {
                          (e.target as HTMLImageElement).style.display = 'none'
                        }}
                      />
                      <span className="game-image-label">{img.tipo}</span>
                    </div>
                  ))}
                </div>
              )}

              <div className="detail-header">
                {gameDetail[0].portada_url && (
                  <img
                    src={gameDetail[0].portada_url}
                    alt={gameDetail[0].titulo}
                    className="detail-cover"
                    onError={(e) => {
                      (e.target as HTMLImageElement).style.display = 'none'
                    }}
                  />
                )}
                <div>
                  <h2>{gameDetail[0].titulo}</h2>
                  <div className="detail-meta">
                    <span className="badge">{gameDetail[0].plataforma_nombre_corto}</span>
                    <span className="badge">{gameDetail[0].region}</span>
                    <span className="badge">{gameDetail[0].anio}</span>
                    <span className="badge">{gameDetail[0].genero}</span>
                  </div>
                  <p className="dev">{gameDetail[0].desarrollador} / {gameDetail[0].publicador}</p>
                </div>
              </div>

              <p className="description">{gameDetail[0].descripcion}</p>

              {downloadError && (
                <div className="error-banner">{downloadError}</div>
              )}

              <div className="detail-actions">
                {aria2Status?.running && gameDetail[1].length > 0 && (() => {
                  const firstRom = gameDetail[1][0]
                  const bestSource = (fuentesPorRom[firstRom.id] ?? []).find(f => f.calidad === 'verified')
                    ?? (fuentesPorRom[firstRom.id] ?? [])[0]
                  return bestSource ? (
                    <button
                      className="download-btn-lg"
                      onClick={() => handleDownload(bestSource.url, firstRom.nombre_archivo)}
                    >
                      ⬇ DESCARGAR
                    </button>
                  ) : null
                })()}
              </div>

              <h3>ROMs disponibles</h3>
              <div className="roms-list">
                {gameDetail[1].map((rom) => (
                  <div key={rom.id} className="rom-card">
                    <div className="rom-info">
                      <strong>{rom.nombre_archivo}</strong>
                      <span className="rom-meta">
                        {formatBytes(rom.tamano_bytes)} · {rom.tipo.toUpperCase()} · MD5: {rom.md5.slice(0, 16)}...
                      </span>
                    </div>
                    <div className="sources-section">
                      <span className="sources-label">
                        Fuentes ({fuentesPorRom[rom.id]?.length ?? 0}):
                      </span>
                      {(fuentesPorRom[rom.id] ?? []).map((f) => (
                        <div key={f.id} className="source-item">
                          <span className={`source-quality ${f.calidad}`}>{f.calidad}</span>
                          <span className="source-url" title={f.url}>{f.url.slice(0, 45)}...</span>
                          {aria2Status?.running && (
                            <button
                              className="download-btn"
                              onClick={() => handleDownload(f.url, rom.nombre_archivo)}
                              title="Descargar con aria2"
                            >
                              ⬇
                            </button>
                          )}
                        </div>
                      ))}
                    </div>
                  </div>
                ))}
                {gameDetail[1].length === 0 && (
                  <p className="no-roms">No hay ROMs disponibles para este juego.</p>
                )}
              </div>
            </div>
          ) : (
            <>
              <div className="search-bar">
                <input
                  type="text"
                  placeholder="Buscar juegos en tiempo real..."
                  value={search}
                  onChange={(e) => setSearch(e.target.value)}
                  autoFocus
                />
                {search && (
                  <button className="clear-btn" onClick={() => setSearch('')}>
                    ✕
                  </button>
                )}
              </div>

              <div className="game-count">{juegos.length} juegos encontrados</div>

              <div className="game-grid">
                {juegos.map((j) => (
                  <div
                    key={j.id}
                    className="game-card"
                    onClick={() => handleSelectGame(j.id)}
                  >
                    {j.portada_url ? (
                      <img
                        src={j.portada_url}
                        alt={j.titulo}
                        className="game-card-cover"
                        onError={(e) => {
                          const target = e.target as HTMLImageElement
                          target.style.display = 'none'
                          const placeholder = target.nextElementSibling
                          if (placeholder) (placeholder as HTMLElement).style.display = 'flex'
                        }}
                      />
                    ) : null}
                    <div
                      className="game-card-cover-placeholder"
                      style={{ display: j.portada_url ? 'none' : 'flex' }}
                    >
                      🎮
                    </div>
                    <div className="game-card-header">
                      <span className="platform-tag">{j.plataforma_nombre_corto}</span>
                      <span className="region-tag">{j.region}</span>
                    </div>
                    <div className="game-card-body">
                      <h3>{j.titulo}</h3>
                      <p className="game-genre">{j.genero}</p>
                      <p className="game-year">{j.desarrollador} · {j.anio}</p>
                    </div>
                  </div>
                ))}
              </div>
            </>
          )}
        </main>
      </div>

      {showDownloads && (
        <div className="downloads-panel">
          <div className="downloads-header">
            <span>Descargas activas</span>
            <span className="downloads-path">
              {aria2Status?.download_dir || ''} · {statusIcon} {statusText}
            </span>
          </div>
          {downloads.length === 0 ? (
            <p className="no-downloads">Sin descargas activas</p>
          ) : (
            downloads.map((d) => (
              <div key={d.gid} className="download-item">
                <div className="download-info">
                  <span className="download-name">{d.filename.split('/').pop() || d.filename}</span>
                  <span className={`download-status ${d.status}`}>
                    {d.status === 'active' ? '⬇ descargando' :
                     d.status === 'waiting' ? '⏳ esperando' :
                     d.status === 'paused' ? '⏸ pausado' :
                     d.status === 'complete' ? '✅ completo' :
                     d.status === 'error' ? `❌ ${d.error_message}` : d.status}
                  </span>
                  <span className="download-progress-text">
                    {formatBytes(d.completed_length)} / {formatBytes(d.total_length)}
                    {d.download_speed > 0 && ` · ${formatBytes(d.download_speed)}/s`}
                  </span>
                </div>
                <div className="progress-bar">
                  <div
                    className="progress-fill"
                    style={{ width: `${Math.min(d.progress, 100)}%` }}
                  />
                </div>
                <div className="download-actions">
                  {d.status === 'active' && (
                    <button className="action-btn" onClick={() => handlePause(d.gid)} title="Pausar">⏸</button>
                  )}
                  {d.status === 'paused' && (
                    <button className="action-btn" onClick={() => handleResume(d.gid)} title="Reanudar">▶</button>
                  )}
                  {(d.status === 'active' || d.status === 'paused' || d.status === 'waiting') && (
                    <button className="action-btn" onClick={() => handleCancel(d.gid)} title="Cancelar">✕</button>
                  )}
                  {d.status === 'complete' && (
                    <>
                      <button
                        className="action-btn"
                        onClick={() => handleVerify(d.gid, d.filename)}
                        disabled={verifying[d.gid]}
                        title="Verificar integridad"
                      >
                        {verifying[d.gid] ? '⏳' : '✓ Verificar'}
                      </button>
                      {integrityResults[d.gid] && (
                        <span className={`integrity-badge ${integrityResults[d.gid].matches_expected === true ? 'match' : integrityResults[d.gid].matches_expected === false ? 'mismatch' : ''}`}>
                          {integrityResults[d.gid].matches_expected === true ? '✅ MD5 OK' :
                           integrityResults[d.gid].matches_expected === false ? '❌ MD5 no coincide' :
                           integrityResults[d.gid].file_exists ? `MD5: ${integrityResults[d.gid].md5.slice(0, 12)}…` : 'Archivo no encontrado'}
                        </span>
                      )}
                    </>
                  )}
                </div>
              </div>
            ))
          )}
        </div>
      )}
    </div>
  )
}

export default App
