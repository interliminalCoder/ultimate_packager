# Ultimate Packager — Memory

## Visión General
App de escritorio (Tauri 2.0 + React + TypeScript) estilo Free Download Manager con catálogo precargado para descarga de ROMs/ISOs de videojuegos con fines de preservación digital.

## Stack
- **App shell:** Tauri 2.0 (Rust)
- **Frontend:** React + TypeScript + CSS custom (dark theme)
- **Backend:** Rust (rusqlite, ureq para RPC)
- **Motor descargas:** aria2c (subproceso con RPC JSON vía HTTP)
- **Base de datos:** SQLite embebida (se genera con seed, se distribuye aparte)

## Estado Actual (22 May 2026)

### Completado
- [x] Proyecto Tauri + React + TypeScript inicializado
- [x] SQLite integrado con schema completo: plataformas, juegos, roms, fuentes, imagenes
- [x] Seed DB con 64 juegos (20 PS2 + 20 N64 + 8 GC + 8 PS1 + 8 GBA) con metadatos reales
- [x] Fuentes curadas: Redump (PS2/GC/PS1) + No-Intro merged (N64/GBA)
- [x] Frontend: sidebar de plataformas, grid de juegos, buscador en tiempo real (50ms debounce)
- [x] Vista detalle de juego con ROMs, fuentes, imágenes (covers)
- [x] Gestor de descargas con aria2c (RPC, health-check, pausa/reanudar/cancelar)
- [x] Panel de descargas con progreso, velocidad, errores visibles
- [x] Verificación de integridad (MD5/SHA1/SHA256 post-descarga)
- [x] Fuentes cargadas por ROM individual (no solo la primera ROM)
- [x] SQL injection corregida (parámetros parametrizados)
- [x] 6 tests unitarios de BD que pasan
- [x] Repo público en GitHub: https://github.com/interliminalCoder/ultimate_packager
- [x] Rediseño estético cristalizado (glassmorphism) estilo Wii/Wii U
- [x] Portadas visibles en tarjetas del grid + vista detalle
- [x] Botón DESCARGAR prominente en vista detalle
- [x] Tarjetas más compactas para más juegos por fila

### Pendiente para próximas sesiones
- [ ] Pipeline de datos en Python (scraper de Internet Archive + No-Intro + Redump)
- [ ] Más plataformas: PSP, Wii, Dreamcast
- [ ] Actualizaciones automáticas de la DB desde GitHub Releases
- [ ] Soporte para películas/series (fase 2)
- [ ] Temas claro/oscuro
- [ ] Sistema de notificaciones del SO

## Estructura del Proyecto
```
ultimate_packager/
├── src/                          # Frontend React
│   ├── App.tsx                   # Componente principal con catálogo + descargas
│   ├── index.css                 # Estilos dark theme
│   ├── main.tsx                  # Entry point
│   └── types.ts                  # Tipos compartidos (Plataforma, Juego, Rom, Fuente, DownloadInfo, Imagen, Aria2Status)
├── src-tauri/                    # Backend Rust
│   ├── src/
│   │   ├── main.rs               # Entry point
│   │   ├── lib.rs                # Tauri commands y app setup
│   │   ├── db.rs                 # Módulo SQLite (schema, seed, queries)
│   │   └── downloader.rs         # Gestor aria2c (subproceso + RPC)
│   ├── data/
│   │   └── seed.sql              # Seed data (40 juegos, ROMs, fuentes, imágenes)
│   ├── Cargo.toml
│   └── tauri.conf.json
├── index.html
├── package.json
├── vite.config.ts
├── tsconfig.json
└── AGENTS.md                     # Este archivo
```

## Arquitectura Clave

### Base de Datos (SQLite)
```sql
plataformas (id, nombre, nombre_corto, fabricante, generacion, tipo, anio_lanzamiento, imagen_url)
juegos (id, id_plataforma, titulo, region, anio, genero, desarrollador, publicador, descripcion, portada_url)
roms (id, id_juego, nombre_archivo, tamano_bytes, md5, tipo)
fuentes (id, id_rom, url, calidad, activo)
imagenes (id, id_juego, tipo, url, descripcion)
```

### aria2c
- Se inicia como subproceso en puerto 16800
- Comunicación vía JSON-RPC HTTP (`http://127.0.0.1:16800/jsonrpc`)
- Descarga en `~/Descargas/ultimate_packager/`
- Health-check periódico con `aria2.getVersion`
- Comandos: `aria2.addUri`, `aria2.tellStatus`, `aria2.pause`, `aria2.unpause`, `aria2.remove`

### Comandos Tauri Expuestos
- `get_plataformas`, `get_juegos`, `get_juego_detalle`, `get_fuentes`, `get_imagenes`
- `check_aria2`, `start_download`, `get_download_status`, `pause_download`, `resume_download`, `cancel_download`, `get_active_downloads`

## Comandos Útiles
```bash
npm run tauri:dev       # Iniciar en modo desarrollo
npm run tauri:build     # Build producción
npm run build           # Build frontend solo
cargo test --lib        # Tests Rust (src-tauri/)
```

## Notas
- El usuario habla español, mantener respuestas y comentarios en español
- Usuario está en Arch Linux, `~/Descargas/` es la carpeta de descargas
- Las URLs de Internet Archive en seed.sql son ilustrativas (patrón Redump/No-Intro) pero los archivos reales pueden no existir; el pipeline de datos las reemplazará
- El manager de aria2 reintenta hasta 10 veces (2s total) esperando que el RPC responda antes de rendirse
