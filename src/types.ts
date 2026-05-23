export interface Plataforma {
  id: number;
  nombre: string;
  nombre_corto: string;
  fabricante: string;
  generacion: number;
  tipo: string;
  anio_lanzamiento: number;
  imagen_url: string;
}

export interface Juego {
  id: number;
  id_plataforma: number;
  titulo: string;
  region: string;
  anio: number;
  genero: string;
  desarrollador: string;
  publicador: string;
  descripcion: string;
  portada_url: string;
  plataforma_nombre: string;
  plataforma_nombre_corto: string;
}

export interface Rom {
  id: number;
  id_juego: number;
  nombre_archivo: string;
  tamano_bytes: number;
  md5: string;
  tipo: string;
}

export interface Fuente {
  id: number;
  id_rom: number;
  url: string;
  calidad: string;
  activo: boolean;
}

export interface DownloadInfo {
  gid: string;
  url: string;
  filename: string;
  status: string;
  total_length: number;
  completed_length: number;
  download_speed: number;
  progress: number;
  error_message: string;
}

export interface Imagen {
  id: number;
  id_juego: number;
  tipo: string;
  url: string;
  descripcion: string;
}

export interface IntegrityResult {
  md5: string;
  sha1: string;
  sha256: string;
  file_exists: boolean;
  matches_expected: boolean | null;
}

export interface Aria2Status {
  running: boolean;
  version: string;
  error: string;
  active_downloads: number;
  download_dir: string;
}
